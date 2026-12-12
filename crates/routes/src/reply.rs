use axum::Json;
use axum::http::StatusCode;
use fgbudget_wire_meta::{ApiError, ResponsableData, ResponseData};

/// What a route of fgbudget's own API answers.
pub(crate) type Reply<T> = Result<Json<ResponseData<T>>, ApiError>;
/// The answer of a route that made something: 201 with what was made.
pub(crate) type Created<T> = Result<(StatusCode, Json<ResponseData<T>>), ApiError>;

pub(crate) fn created<T: ResponsableData>(data: ResponseData<T>) -> Created<T> {
    Ok((StatusCode::CREATED, Json(data)))
}
