//! Every tool an MCP client or the assistant may call: its schema, the check of its
//! arguments, its authorization, and the API handler that answers it. No transport here.

mod call;
mod caller;
mod catalog;
mod changes;
mod outcome;
mod output;
mod propose;
mod props;
mod read;
mod record;
pub mod schema;
mod tool;
mod write;

#[cfg(test)]
mod tests;

pub use call::{Unknown, call};
pub use caller::Caller;
pub use catalog::{catalog, find, offered};
pub use outcome::{MAX_ANSWER_BYTES, Outcome, TOO_LARGE_CODE};
pub use props::{DEFAULT_PAGE_ROWS, MAX_PAGE_ROWS};
pub use tool::{Class, Tool};
