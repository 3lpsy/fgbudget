use std::panic::AssertUnwindSafe;

use axum::Json;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use fgbudget_actual_wire::ErrorReply;
use futures_util::FutureExt;

use crate::request_log::route_template;

/// Answers upstream's 500 body when anything below panics. The panic hook has already logged
/// the message and backtrace; this keeps the connection and the request log line.
pub async fn catch_panics(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let route = route_template(&request);
    match AssertUnwindSafe(next.run(request)).catch_unwind().await {
        Ok(response) => response,
        Err(_) => {
            tracing::error!(%method, route, "handler panicked");
            let body = Json(ErrorReply::internal());
            (StatusCode::INTERNAL_SERVER_ERROR, body).into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::middleware::from_fn;
    use axum::routing::get;
    use tower::ServiceExt;

    use super::catch_panics;

    #[tokio::test]
    async fn a_panic_answers_the_500_body_without_its_message() {
        async fn boom() -> &'static str {
            panic!("secret detail")
        }
        let app = Router::new()
            .route("/boom", get(boom))
            .layer(from_fn(catch_panics));
        let request = Request::get("/boom").body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(
            String::from_utf8(bytes.to_vec()).unwrap(),
            r#"{"status":"error","reason":"internal-error"}"#
        );
    }
}
