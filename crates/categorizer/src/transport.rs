use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fgbudget_trace_context::{
    note_peer, note_resends, note_status, note_upstream_code, traceparent,
};
use fgbudget_utils::error_chain;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde_json::Value;

use crate::{CategorizerError, Settings};

// A reply is a few hundred bytes of JSON; the envelope around it is not much more.
const MAX_REPLY_BYTES: usize = 256 * 1024;
/// No wait before a resend is longer, however often the first one doubled.
const MAX_BACKOFF: Duration = Duration::from_secs(8);
// A refusal is read only this far, and only for its machine code.
const MAX_REFUSAL_BYTES: usize = 4096;
/// A ceiling only: a stream's reader ends it first, when it idles or its deadline passes.
const MAX_STREAM: Duration = Duration::from_secs(3600);

/// The wait before resend number `resend`, counted from 1: `base` doubled each time, capped,
/// and then somewhere in its upper half, so callers that failed together do not return together.
pub(crate) fn backoff(base: Duration, resend: u32, spread: u32) -> Duration {
    let doubled = base.saturating_mul(1_u32 << resend.saturating_sub(1).min(16));
    let half = doubled.min(MAX_BACKOFF) / 2;
    half + half.saturating_mul(spread % 1024) / 1024
}

// The clock's nanoseconds: nothing rides on it but the spread of a wait.
fn spread() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos())
}

/// Posts one chat completion and returns the answer's bytes. Only a transport error is tried
/// again: a status, a timeout or an oversized answer would come back the same and cost more.
pub(crate) async fn post(
    http: &reqwest::Client,
    settings: &Settings,
    body: &Value,
) -> Result<Vec<u8>, CategorizerError> {
    let bytes = serde_json::to_vec(body)
        .map_err(|_| CategorizerError::Transport("the request could not be encoded".to_owned()))?;
    let mut retries = 0;
    loop {
        match post_once(http, settings, bytes.clone()).await {
            Err(CategorizerError::Transport(error)) if retries < settings.max_retries => {
                retries += 1;
                let wait = backoff(settings.retry_backoff, retries, spread());
                let wait_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
                let attempt = retries;
                tracing::debug!(attempt, wait_ms, %error, "the model call is sent again");
                tokio::time::sleep(wait).await;
            }
            answer => {
                note_resends(retries);
                return answer;
            }
        }
    }
}

async fn post_once(
    http: &reqwest::Client,
    settings: &Settings,
    bytes: Vec<u8>,
) -> Result<Vec<u8>, CategorizerError> {
    let mut response = open_response(http, settings, bytes, false).await?;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if body.len() + chunk.len() > MAX_REPLY_BYTES {
            return Err(CategorizerError::TooLarge(MAX_REPLY_BYTES));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// Sends one request and waits at most `request_timeout` for the answer to begin. A whole
/// answer must also end within it; a stream is bounded by its reader's idle time and deadline.
pub(crate) async fn open_response(
    http: &reqwest::Client,
    settings: &Settings,
    bytes: Vec<u8>,
    is_stream: bool,
) -> Result<reqwest::Response, CategorizerError> {
    let url = settings.endpoint.completions_url();
    note_endpoint(&url);
    let (accept, whole) = if is_stream {
        ("text/event-stream", MAX_STREAM)
    } else {
        ("application/json", settings.request_timeout)
    };
    let mut request = http
        .post(url)
        .timeout(whole)
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, accept)
        .body(bytes);
    if let Some(key) = &settings.api_key {
        // `bearer_auth` marks the header sensitive, which keeps it out of reqwest's debug output.
        request = request.bearer_auth(key.expose());
    }
    // The model gateway is the operator's own, so its spans may join this trace.
    if let Some(parent) = traceparent() {
        request = request.header("traceparent", parent);
    }
    let sent = tokio::time::timeout(settings.request_timeout, request.send()).await;
    let mut response = sent
        .map_err(|_| CategorizerError::Timeout)?
        .map_err(transport)?;
    let status = response.status();
    note_status(status.as_u16());
    if !status.is_success() {
        note_refusal(&mut response).await;
        return Err(CategorizerError::Status(status.as_u16()));
    }
    Ok(response)
}

// Without its URL: reqwest appends it to the message, and a caller may log the message.
fn transport(error: reqwest::Error) -> CategorizerError {
    if error.is_timeout() {
        CategorizerError::Timeout
    } else {
        CategorizerError::Transport(error_chain(&error.without_url()))
    }
}

// The host and the fixed path only: the endpoint carries no credential, query or fragment.
fn note_endpoint(url: &str) {
    let Ok(url) = url::Url::parse(url) else {
        return;
    };
    let Some(host) = url.host_str() else {
        return;
    };
    let host = match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    };
    note_peer(&host, Some(url.path()));
}

/// Keeps the machine code of a refusal (`error.code`, else `error.type`) for the call's log
/// line. The message beside it is never read: a gateway may quote the prompt there.
async fn note_refusal(response: &mut reqwest::Response) {
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        if body.len() + chunk.len() > MAX_REFUSAL_BYTES {
            return;
        }
        body.extend_from_slice(&chunk);
    }
    if let Some(code) = refusal_code(&body) {
        note_upstream_code(&code);
    }
}

pub(crate) fn refusal_code(body: &[u8]) -> Option<String> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let error = answer.get("error")?;
    ["code", "type"]
        .into_iter()
        .find_map(|name| match error.get(name)? {
            Value::String(code) if !code.is_empty() => Some(code.clone()),
            Value::Number(code) => Some(code.to_string()),
            _ => None,
        })
}
