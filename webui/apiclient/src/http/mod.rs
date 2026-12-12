#[cfg(target_arch = "wasm32")]
mod deadline;
#[cfg(not(target_arch = "wasm32"))]
mod none;
#[cfg(target_arch = "wasm32")]
mod stream;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use none::FetchTransport;
#[cfg(target_arch = "wasm32")]
pub use web::FetchTransport;
