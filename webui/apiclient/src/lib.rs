//! The `Backend` traits over HTTP: `/api/v1/` as `docs/internal/API.md` describes it, with the
//! session cookie the server sets and the chosen budget the browser keeps between calls.

mod address;
mod client;
mod envelope;
mod failure;
mod http;
mod query;
mod resource;
mod storage;
mod transport;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use address::{CALLBACK_PATH, Handover, handover, is_sign_in_pending, return_path};
pub use client::HttpBackend;
pub use failure::{Failure, observe, on_failure};
pub use http::FetchTransport;
pub use transport::{ApiRequest, ApiResponse, Method, Transport};
