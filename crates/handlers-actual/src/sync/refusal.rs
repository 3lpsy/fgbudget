use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::{ActualError, TextError};
use fgbudget_queries::QueryError;

use crate::error;

/// How a `/sync` route refuses. Upstream words most of its refusals as a bare string and a
/// few as the JSON envelope, and clients read both.
#[derive(Debug)]
pub enum SyncRefusal {
    Text(TextError),
    Json(ActualError),
}

impl From<TextError> for SyncRefusal {
    fn from(error: TextError) -> Self {
        Self::Text(error)
    }
}

impl From<ActualError> for SyncRefusal {
    fn from(error: ActualError) -> Self {
        Self::Json(error)
    }
}

impl IntoResponse for SyncRefusal {
    fn into_response(self) -> Response {
        match self {
            Self::Text(error) => error.into_response(),
            Self::Json(error) => error.into_response(),
        }
    }
}

/// `400` with one of upstream's reason strings, or one of fgbudget's own in its place.
pub(crate) fn text(reason: &'static str) -> SyncRefusal {
    TextError::bad_request(reason).into()
}

/// What fgbudget answers wherever a request would make a file end-to-end encrypted.
pub(crate) fn no_encryption() -> SyncRefusal {
    text("encryption-not-supported")
}

/// Upstream's refusal of an actor the file was not given to.
pub(crate) fn denied() -> SyncRefusal {
    TextError::new(StatusCode::FORBIDDEN, "file-access-not-allowed").into()
}

/// The body was over the route's limit.
pub(crate) fn too_large() -> SyncRefusal {
    ActualError::new(StatusCode::PAYLOAD_TOO_LARGE, "payload-too-large").into()
}

/// Upstream's 500. The cause is logged here and never sent.
pub(crate) fn internal(error: &(dyn std::error::Error + 'static)) -> SyncRefusal {
    error::internal(error).into()
}

pub(crate) fn query(error: QueryError) -> SyncRefusal {
    error::query_error(error).into()
}
