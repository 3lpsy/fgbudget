//! Tracing setup: every event becomes one record, written to standard error as JSON or text.
//! Installed before configuration is read.

mod buffer;
mod dictionary;
mod feed;
mod filter;
mod init;
mod layer;
mod output;
mod query;
mod record;
mod redact;
mod render;
mod visit;

#[cfg(test)]
mod tests;

pub use buffer::{LogBuffer, LogEntry};
pub use dictionary::{FIELDS, RETIRED_FIELDS};
pub use feed::{Feed, unfed};
pub use fgbudget_utils::is_denied_field;
pub use init::{buffer, capture, capture_feed, configure, feed, init};
pub use query::{LogOrder, LogQuery};
pub use record::Level;
pub use render::Format;
