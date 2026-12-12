use std::time::Duration;

use fgbudget_tls_trust::{CaFile, client_config};
use reqwest::redirect::Policy;
use serde::Deserialize;

use crate::OidcError;

/// How long the provider is given. Upstream gives a request 20 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub connect: Duration,
    pub request: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            request: Duration::from_secs(20),
        }
    }
}
/// A discovery document is a few kilobytes; an error page is not read past this.
const MAX_ANSWER_BYTES: usize = 256 * 1024;

#[derive(Deserialize)]
struct ErrorAnswer {
    #[serde(default)]
    error: String,
}

/// The HTTP client of the provider. The trust store is only read for a URL that uses it.
pub(crate) fn client(
    is_https: bool,
    ca: Option<CaFile>,
    timeouts: Timeouts,
) -> Result<reqwest::Client, OidcError> {
    // A redirect could carry the code and the secret to another host.
    let mut http = reqwest::Client::builder()
        .redirect(Policy::none())
        .connect_timeout(timeouts.connect)
        .timeout(timeouts.request)
        .no_proxy();
    if is_https {
        http = http.use_preconfigured_tls(client_config(ca)?);
    }
    http.build()
        .map_err(|error| OidcError::Build(error.without_url().to_string()))
}

/// Sends one request and reads its bounded answer. A refusal names the provider's error code
/// alone: its description can quote what was sent.
pub(crate) async fn answer(request: reqwest::RequestBuilder) -> Result<Vec<u8>, OidcError> {
    let (client, request) = request.build_split();
    let request = request.map_err(transport)?;
    note_endpoint(request.url());
    let mut response = client.execute(request).await.map_err(transport)?;
    let status = response.status();
    fgbudget_trace_context::note_status(status.as_u16());
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(OidcError::Decode);
        }
        body.extend_from_slice(&chunk);
    }
    if status.is_success() {
        return Ok(body);
    }
    let code = serde_json::from_slice::<ErrorAnswer>(&body)
        .map(|answer| answer.error)
        .unwrap_or_default();
    let is_code =
        (1..=40).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    Err(if is_code {
        fgbudget_trace_context::note_upstream_code(&code);
        OidcError::Refused(code)
    } else {
        OidcError::Status(status.as_u16())
    })
}

// Without its URL: reqwest appends it to the message, and a caller may log the message.
fn transport(error: reqwest::Error) -> OidcError {
    OidcError::Transport(fgbudget_utils::error_chain(&error.without_url()))
}

// The host and path only, for the call's log line: a query can carry a code or a state.
fn note_endpoint(url: &reqwest::Url) {
    let Some(host) = url.host_str() else {
        return;
    };
    let host = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    };
    fgbudget_trace_context::note_peer(&host, Some(url.path()));
}
