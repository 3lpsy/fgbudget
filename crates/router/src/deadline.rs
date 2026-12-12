use std::time::Duration;

use axum::Json;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use fgbudget_actual_wire::ErrorReply;
use fgbudget_config::Http;
use fgbudget_route_table::{Pace, Protocol};
use fgbudget_wire_meta::ApiError;

/// The reason an Actual route gives for a 503. Upstream has no such answer; a client reads
/// any non-200 as a failed request.
const ACTUAL_REASON: &str = "timeout";

/// How long one route may take, and whose error shape says that it took longer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Deadline {
    pub limit: Duration,
    pub protocol: Protocol,
}

impl Deadline {
    pub(crate) fn of(http: &Http, pace: Pace, protocol: Protocol) -> Self {
        let seconds = match pace {
            Pace::Quick => http.request_timeout_secs,
            Pace::Long => http.long_request_timeout_secs,
        };
        Self {
            limit: Duration::from_secs(seconds),
            protocol,
        }
    }
}

/// Answers 503 for a request that outlives its route's limit, guard and body included. The
/// handler is dropped where it waits, as it is when a client hangs up.
pub(crate) async fn enforce(
    State(deadline): State<Deadline>,
    request: Request,
    next: Next,
) -> Response {
    if let Ok(response) = tokio::time::timeout(deadline.limit, next.run(request)).await {
        return response;
    }
    let limit_ms = u64::try_from(deadline.limit.as_millis()).unwrap_or(u64::MAX);
    tracing::warn!(limit_ms, "request timed out");
    match deadline.protocol {
        Protocol::Api => ApiError::unavailable("The request took too long").into_response(),
        Protocol::Mcp => fgbudget_mcp::refused(&ApiError::unavailable("The request took too long")),
        Protocol::Actual => {
            let body = Json(ErrorReply::new(ACTUAL_REASON));
            (StatusCode::SERVICE_UNAVAILABLE, body).into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::middleware::from_fn_with_state;
    use axum::routing::get;
    use fgbudget_route_table::Protocol;
    use tower::ServiceExt;

    use super::{Deadline, enforce};

    async fn answer(protocol: Protocol, path: &str) -> (StatusCode, String) {
        async fn slow() -> &'static str {
            tokio::time::sleep(Duration::from_secs(30)).await;
            "late"
        }
        let deadline = Deadline {
            limit: Duration::from_millis(40),
            protocol,
        };
        let app = Router::new()
            .route("/slow", get(slow))
            .route("/quick", get(|| async { "on time" }))
            .layer(from_fn_with_state(deadline, enforce));
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn deadline_a_slow_actual_route_answers_503_in_upstreams_shape() {
        let (status, body) = answer(Protocol::Actual, "/slow").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body, r#"{"status":"error","reason":"timeout"}"#);
    }

    #[tokio::test]
    async fn deadline_a_slow_api_route_answers_503_in_the_envelope() {
        let (status, body) = answer(Protocol::Api, "/slow").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert!(body.contains("unavailable"), "{body}");
        assert!(json.is_object(), "{body}");
    }

    #[tokio::test]
    async fn deadline_a_route_inside_its_limit_is_untouched() {
        let (status, body) = answer(Protocol::Api, "/quick").await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "on time"));
    }
}
