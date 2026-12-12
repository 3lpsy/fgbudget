//! The error vocabulary of fgbudget's own API and the helpers every crate's log lines share. No
//! dependencies, so it compiles for wasm.

pub mod constants;
mod error_chain;
mod redact;
mod request_id;
mod row_id;
mod status;

pub use error_chain::error_chain;
pub use redact::is_denied_field;
pub use request_id::next_request_id;
pub use row_id::{MAX_ROW_ID_CHARS, is_row_id};
pub use status::status_for_code;
