//! One request to the bridge with its redirects, and what a log may say of it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use fgbudget_utils::error_chain;
use reqwest::header::LOCATION;
use reqwest::{RequestBuilder, StatusCode};
use url::Url;

use crate::{Client, SimplefinError, redirect};

impl Client {
    /// One request, given `timeout` from its start to the end of its body, redirects
    /// included, read up to `max_bytes`. A redirect is followed up to `Limits::max_redirects` times and only
    /// where `redirect::is_allowed`; its path is logged only when `is_path_logged`.
    pub(crate) async fn send(
        &self,
        request: RequestBuilder,
        max_bytes: usize,
        timeout: Duration,
        is_path_logged: bool,
        redirects: &AtomicU32,
    ) -> Result<(StatusCode, Vec<u8>), SimplefinError> {
        let started = Instant::now();
        let mut request = request.build().map_err(transport)?;
        let first = request.url().clone();
        let (most, siblings) = (
            self.limits.max_redirects,
            self.limits.is_sibling_redirect_followed,
        );
        for hop in 0..=most {
            let left = timeout.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Err(SimplefinError::Timeout);
            }
            *request.timeout_mut() = Some(left);
            let again = request.try_clone();
            let (asked, method) = (request.url().clone(), request.method().clone());
            let mut response = self.http.execute(request).await.map_err(transport)?;
            let status = response.status();
            fgbudget_trace_context::note_status(status.as_u16());
            if !status.is_redirection() {
                let mut body = Vec::new();
                while let Some(chunk) = response.chunk().await.map_err(transport)? {
                    if body.len() + chunk.len() > max_bytes {
                        return Err(SimplefinError::TooLarge(max_bytes));
                    }
                    body.extend_from_slice(&chunk);
                }
                return Ok((status, body));
            }
            let location = response.headers().get(LOCATION);
            if !redirect::is_followable(status, &method) {
                redirect::note(status.as_u16(), &asked, location, is_path_logged, false);
                return Ok((status, Vec::new()));
            }
            let to = redirect::next(&first, &asked, location, siblings);
            let followed = to.is_ok() && hop < most;
            redirect::note(status.as_u16(), &asked, location, is_path_logged, followed);
            // A request without a body always clones.
            request = again.ok_or(SimplefinError::TooManyRedirects)?;
            *request.url_mut() = to?;
            if hop < most {
                redirects.fetch_add(1, Ordering::Relaxed);
            }
        }
        Err(SimplefinError::TooManyRedirects)
    }
}

// Without its URL: reqwest appends it to the message, and a caller may log the message.
pub(crate) fn transport(error: reqwest::Error) -> SimplefinError {
    if error.is_timeout() {
        SimplefinError::Timeout
    } else {
        SimplefinError::Transport(error_chain(&error.without_url()))
    }
}

/// A request's query for a log: dates, flags and the version as sent, account ids as a count.
pub(crate) fn loggable(pairs: &[(&'static str, String)]) -> String {
    let accounts = pairs.iter().filter(|(key, _)| *key == "account").count();
    let mut said: Vec<String> = pairs
        .iter()
        .filter(|(key, _)| *key != "account")
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    if accounts > 0 {
        said.push(format!("account x{accounts}"));
    }
    said.join(" ")
}

/// A URL's host with its port when it names one, as an outbound line's `peer_host`.
pub(crate) fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

/// The UTC day of a Unix second as `YYYY-MM-DD`, for a log line; empty outside the calendar.
pub(crate) fn day_of(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|time| time.date_naive().to_string())
        .unwrap_or_default()
}
