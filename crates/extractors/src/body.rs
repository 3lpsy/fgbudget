use axum::Json;
use axum::extract::{FromRequest, Request};
use fgbudget_wire_meta::{ApiError, RequestData};
use serde::de::DeserializeOwned;
use validator::Validate;

/// A request body: the `{"data": ...}` envelope, parsed and validated.
#[derive(Debug, Clone)]
pub struct Body<T>(pub T);

impl<T, S> FromRequest<S> for Body<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ApiError;

    // Axum's own rejection text can quote the input, so every parse failure reads the same.
    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(envelope) = Json::<RequestData<T>>::from_request(request, state)
            .await
            .map_err(|_| ApiError::parsing("Failed to parse the request body"))?;
        envelope.data.validate()?;
        Ok(Self(envelope.data))
    }
}
