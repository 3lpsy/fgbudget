use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use fgbudget_utils::constants::{VALIDATION_PARAMS_FIELD, VALIDATION_PARSING_CODE};
use fgbudget_wire_meta::ApiError;
use serde::de::DeserializeOwned;
use validator::Validate;

/// A query string, parsed and validated.
#[derive(Debug, Clone)]
pub struct Query<T>(pub T);

impl<T, S> FromRequestParts<S> for Query<T>
where
    T: DeserializeOwned + Validate,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let axum::extract::Query(value) =
            axum::extract::Query::<T>::from_request_parts(parts, state)
                .await
                .map_err(|_| {
                    ApiError::new(
                        VALIDATION_PARAMS_FIELD,
                        VALIDATION_PARSING_CODE,
                        "Failed to parse the query parameters",
                    )
                })?;
        value.validate()?;
        Ok(Self(value))
    }
}
