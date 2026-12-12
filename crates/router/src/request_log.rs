use std::net::SocketAddr;
use std::time::Instant;

use axum::extract::{ConnectInfo, FromRequestParts, MatchedPath, Request, State};
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::Response;
use fgbudget_trace_context::{count_statements, note_statements};
use fgbudget_utils::next_request_id;
use tracing::Instrument;

/// What is logged for a path no route matched. The path itself is the client's to choose.
const UNMATCHED: &str = "unmatched";

/// The route's template, such as `/sync/{action}`. Never the path as sent: a mistyped URL can
/// hold anything.
pub(crate) fn route_template(request: &Request) -> String {
    request
        .extensions()
        .get::<MatchedPath>()
        .map_or(UNMATCHED, MatchedPath::as_str)
        .to_owned()
}

/// The header that names the request in the log, on the way in and on the way out. Only the
/// front may set it; `trace_request` decides alone whether a `traceparent` is continued.
pub(crate) const REQUEST_ID_HEADER: &str = "x-request-id";
const MAX_REQUEST_ID_BYTES: usize = 64;

/// What the request log is told at start: `log.slow_request_ms`, 0 for never.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RequestLog {
    pub slow_request_ms: u64,
}

/// Drops the request id of a request that did not come through the front on loopback. Only
/// the front may name a request: anyone else could plant an id in the log.
pub(crate) async fn trust_front_only(request: Request, next: Next) -> Response {
    let (mut parts, body) = request.into_parts();
    let peer = ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await;
    let is_front = peer.is_ok_and(|ConnectInfo(peer)| peer.ip().is_loopback());
    if !is_front {
        parts.headers.remove(REQUEST_ID_HEADER);
    }
    next.run(Request::from_parts(parts, body)).await
}

/// An id the front chose, if it is one: short, and only letters, digits, `.`, `_` and `-`.
fn given_request_id(request: &Request) -> Option<String> {
    let value = request.headers().get(REQUEST_ID_HEADER)?.to_str().ok()?;
    let is_id = (1..=MAX_REQUEST_ID_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte));
    is_id.then(|| value.to_owned())
}

/// One span and one line per request. Every line logged while it is answered carries the
/// span's correlation id and route, and who is asking and for which budget once the guard
/// and the scope know. Reads log at debug; anything else would be a change and logs at info,
/// so it shows at the default level. A request slower than the threshold is warned about.
pub(crate) async fn log_requests(
    State(settings): State<RequestLog>,
    request: Request,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let route = route_template(&request);
    let request_id = given_request_id(&request).unwrap_or_else(next_request_id);
    let span = tracing::info_span!(
        "request",
        request_id = %request_id,
        %method,
        route = %route,
        trace_id = tracing::field::Empty,
        user_id = tracing::field::Empty,
        read_only = tracing::field::Empty,
        budget_id = tracing::field::Empty,
    );
    // With trace export on, a line names its trace so the two can be found from each other.
    if let Some(identity) = fgbudget_trace_context::current_identity() {
        span.record("trace_id", identity.trace_id.as_str());
    }
    let started = Instant::now();
    let answered = async {
        // Counts and time only: enough to tell a slow handler from a slow database.
        let (response, db) = count_statements(next.run(request)).await;
        let status = response.status().as_u16();
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let (db_statements, db_ms) = (db.count, db.elapsed_ms());
        note_statements(db);
        if method.is_safe() {
            tracing::debug!(status, elapsed_ms, db_statements, db_ms, "request");
        } else {
            tracing::info!(status, elapsed_ms, db_statements, db_ms, "request");
        }
        let slow_request_ms = settings.slow_request_ms;
        if slow_request_ms > 0 && elapsed_ms >= slow_request_ms {
            tracing::warn!(
                status,
                elapsed_ms,
                db_statements,
                db_ms,
                slow_request_ms,
                "slow request"
            );
        }
        response
    };
    let mut response = answered.instrument(span).await;
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(REQUEST_ID_HEADER, value);
    }
    response
}
