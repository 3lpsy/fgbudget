use std::time::Duration;

use chrono::Utc;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use reqwest::{Method, StatusCode};

use crate::store::sigv4::{self, EMPTY_PAYLOAD, Signable};
use crate::store::target::Target;
use crate::store::{Credentials, StoreError};

/// One bodiless request to the bucket. `path` and `query` are already encoded.
pub(crate) struct Call {
    pub(crate) method: Method,
    pub(crate) path: String,
    pub(crate) query: String,
    /// The copy source, when the request is a server-side copy.
    pub(crate) copy_source: Option<String>,
    pub(crate) max_bytes: usize,
}

/// Signs and sends one call and reads its answer up to the call's limit.
pub(crate) async fn send(
    http: &reqwest::Client,
    target: &Target,
    credentials: &Credentials,
    timeout: Duration,
    call: Call,
) -> Result<(StatusCode, Vec<u8>), StoreError> {
    let amz_date = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let extra: Vec<(&str, &str)> = call
        .copy_source
        .iter()
        .map(|source| ("x-amz-copy-source", source.as_str()))
        .collect();
    let signable = Signable {
        method: call.method.as_str(),
        host: &target.host,
        path: &call.path,
        query: &call.query,
        amz_date: &amz_date,
        extra: &extra,
    };
    let unsigned = StoreError::Transport("the request could not be signed".to_owned());
    let mut authorization = sigv4::authorization(credentials, &target.region, &signable)
        .and_then(|value| HeaderValue::from_str(&value).ok())
        .ok_or(unsigned)?;
    // Sensitive headers stay out of reqwest's debug output.
    authorization.set_sensitive(true);
    let mut request = http
        .request(call.method.clone(), target.url(&call.path, &call.query))
        .timeout(timeout)
        .header("x-amz-date", &amz_date)
        .header("x-amz-content-sha256", EMPTY_PAYLOAD)
        .header(AUTHORIZATION, authorization);
    if let Some(source) = &call.copy_source {
        // S3 refuses a PUT without a length, and a copy has no body.
        request = request.header("x-amz-copy-source", source).body(Vec::new());
    }
    // The host only: a path names an object, and its key is a message's.
    fgbudget_trace_context::note_peer(&target.host, None);
    let mut response = request.send().await.map_err(transport)?;
    let status = response.status();
    fgbudget_trace_context::note_status(status.as_u16());
    let is_declared_too_large = response
        .content_length()
        .is_some_and(|length| length > call.max_bytes as u64);
    if is_declared_too_large {
        return Err(StoreError::TooLarge(call.max_bytes));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport)? {
        if body.len() + chunk.len() > call.max_bytes {
            return Err(StoreError::TooLarge(call.max_bytes));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((status, body))
}

pub(crate) fn ensure_success(status: StatusCode) -> Result<(), StoreError> {
    match status {
        status if status.is_success() => Ok(()),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(StoreError::Denied),
        StatusCode::NOT_FOUND => Err(StoreError::NotFound),
        status => Err(StoreError::Status(status.as_u16())),
    }
}

// Without its URL: reqwest appends it to the message, and a caller may log the message.
fn transport(error: reqwest::Error) -> StoreError {
    if error.is_timeout() {
        StoreError::Timeout
    } else {
        StoreError::Transport(fgbudget_utils::error_chain(&error.without_url()))
    }
}
