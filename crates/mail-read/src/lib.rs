//! What a received message is about, read by patterns and, when it is on, a local model.

mod error;
mod model;
mod patterns;
mod reading;

#[cfg(test)]
mod tests;

pub use error::ReadError;
pub use model::{ModelReader, ModelSettings};
pub use patterns::patterns;
pub use reading::{Found, Input, Line, Reading, Source};
