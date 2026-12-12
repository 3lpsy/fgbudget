use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::{ApiError, ResponseData};

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status =
            StatusCode::from_u16(self.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        log_refusal(status, &self);
        (status, Json(ResponseData::<()>::from(self))).into_response()
    }
}

/// The client sees only the envelope, so this line is where the reason stays visible. Only
/// the server's own failure is an error. A refusal is the client's doing and reads at info;
/// a 401 is what every page asks before sign-in, so it is said at debug.
fn log_refusal(status: StatusCode, error: &ApiError) {
    let code = status.as_u16();
    if status.is_server_error() {
        tracing::error!(status = code, errors = %error.0, "request error");
    } else if status == StatusCode::UNAUTHORIZED {
        tracing::debug!(status = code, errors = %error.0, "request refused");
    } else {
        tracing::info!(status = code, errors = %error.0, "request refused");
    }
}
