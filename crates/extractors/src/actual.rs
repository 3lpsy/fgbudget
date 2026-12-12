use axum::Json;
use axum::body::Bytes;
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use fgbudget_actual_wire::ErrorReply;
use serde::de::DeserializeOwned;

use crate::credential::is_json;

/// A failed request as an Actual client reads it: a status and upstream's error envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualError {
    pub status: StatusCode,
    pub reply: ErrorReply,
}

impl ActualError {
    pub fn new(status: StatusCode, reason: impl Into<String>) -> Self {
        Self {
            status,
            reply: ErrorReply::new(reason),
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.reply.details = Some(details.into());
        self
    }
}

impl IntoResponse for ActualError {
    fn into_response(self) -> Response {
        (self.status, Json(self.reply)).into_response()
    }
}

/// A JSON body of the Actual protocol. A request without a JSON body reads as an empty
/// object, as upstream's handlers treat it, so each can answer its own reason for what is
/// missing. JSON that does not fit the shape is refused without repeating it.
#[derive(Debug, Clone)]
pub struct ActualJson<T>(pub T);

impl<T, S> FromRequest<S> for ActualJson<T>
where
    T: DeserializeOwned + Default,
    S: Send + Sync,
{
    type Rejection = ActualError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let has_json = is_json(request.headers());
        let bytes = Bytes::from_request(request, state)
            .await
            .map_err(|_| ActualError::new(StatusCode::PAYLOAD_TOO_LARGE, "payload-too-large"))?;
        if !has_json || bytes.is_empty() {
            return Ok(Self(T::default()));
        }
        serde_json::from_slice(&bytes)
            .map(Self)
            .map_err(|_| ActualError::new(StatusCode::BAD_REQUEST, "invalid-request-body"))
    }
}

/// A query string of the Actual protocol. One that does not parse reads as empty, so the
/// handler answers its own reason for the parameter it misses.
#[derive(Debug, Clone)]
pub struct ActualQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ActualQuery<T>
where
    T: DeserializeOwned + Default,
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let parsed = axum::extract::Query::<T>::from_request_parts(parts, state).await;
        Ok(Self(parsed.map(|query| query.0).unwrap_or_default()))
    }
}
