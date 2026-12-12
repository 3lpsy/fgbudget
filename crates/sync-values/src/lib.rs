//! The tagged strings a sync message carries in `value`: `0:` null, `N:` number, `S:` string.

mod codec;
mod error;
mod number_format;
mod parse_float;
mod value;

pub use codec::{deserialize, deserialize_safe, serialize};
pub use error::ValueError;
pub use value::Value;

#[cfg(test)]
mod tests;
