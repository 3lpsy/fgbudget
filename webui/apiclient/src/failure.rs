//! A failed call as monitoring reports it. The page registers one reporter; without it nothing is
//! kept. Credentials are redacted where the report leaves the page, never here.
use std::cell::Cell;

use crate::envelope::first_error;
use crate::{ApiResponse, Method};

/// Characters of a server's error body kept with its report.
const BODY_LIMIT: usize = 2048;

/// One call that got no answer, or an answer outside 2xx other than 401 and 403, which only
/// mean the session ended or the sign-in may not. Field names are the RUM bridge's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// `server` for an error status, `transport` when no answer arrived.
    pub error_kind: &'static str,
    pub message: String,
    pub http_method: &'static str,
    pub http_status: Option<u16>,
    /// The path from the origin, with its query.
    pub url: String,
    pub server_error_code: Option<String>,
    /// The server's error body.
    pub server_error: Option<String>,
}

thread_local! {
    static REPORTER: Cell<Option<fn(&Failure)>> = const { Cell::new(None) };
}

/// Sends every later failed call to `reporter`.
pub fn on_failure(reporter: fn(&Failure)) {
    REPORTER.with(|cell| cell.set(Some(reporter)));
}

impl Failure {
    /// The failure an outcome stands for, or `None` when it is a 2xx, 401 or 403 answer.
    pub fn of(method: Method, url: &str, outcome: &Result<ApiResponse, String>) -> Option<Self> {
        let failure = |error_kind, message, http_status, code, body| Self {
            error_kind,
            message,
            http_method: method.as_str(),
            http_status,
            url: url.to_owned(),
            server_error_code: code,
            server_error: body,
        };
        match outcome {
            Err(reason) => Some(failure("transport", reason.clone(), None, None, None)),
            Ok(response) if (200..300).contains(&response.status) => None,
            Ok(response) if matches!(response.status, 401 | 403) => None,
            Ok(ApiResponse { status, body }) => {
                let said = first_error(body).map(|(_, code, message)| (code, message));
                let message = match &said {
                    Some((_, message)) => format!("HTTP {status}: {message}"),
                    None => format!("HTTP {status}"),
                };
                let code = said.map(|(code, _)| code);
                Some(failure(
                    "server",
                    message,
                    Some(*status),
                    code,
                    Some(cut(body)),
                ))
            }
        }
    }
}

/// Hands a failed outcome to the reporter, if one is registered, and returns the outcome. Every
/// transport that reaches the network calls it once per call.
pub fn observe(
    method: Method,
    url: &str,
    outcome: Result<ApiResponse, String>,
) -> Result<ApiResponse, String> {
    if let Some(reporter) = REPORTER.with(Cell::get)
        && let Some(failure) = Failure::of(method, url, &outcome)
    {
        reporter(&failure);
    }
    outcome
}

fn cut(body: &str) -> String {
    body.chars().take(BODY_LIMIT).collect()
}
