//! Envelopes, the unified error and pagination that every endpoint of fgbudget's own API shares.
//! Wasm-safe without features.

#[cfg(feature = "axum")]
mod axum_support;
mod cursor;
#[cfg(feature = "db")]
mod db;
mod error;
mod pagination;
mod request;
mod response;

pub use cursor::{
    Cursor, CursorPage, CursorQuery, MAX_CURSOR_BYTES, PAGE_SIZE_CEILING, PageLimits, take_page,
};
pub use error::ApiError;
pub use pagination::{Pagination, Paginator};
pub use request::RequestData;
pub use response::{
    ResponsableData, ResponseData, SerializableValidationErrors, ValidationErrorField,
};

#[cfg(test)]
mod tests;
