//! MCP's JSON-RPC over one HTTP POST, both protocol eras, pure: read a message and its
//! headers, decide its era, and shape every result and error. No server state here.

mod answer;
pub mod codes;
mod headers;
mod message;
mod results;
mod version;

#[cfg(test)]
mod tests;

pub use answer::{Answer, Id, ServerInfo};
pub use headers::{Header, Sent};
pub use message::{Incoming, Request, read};
pub use results::{Listed, TTL_MS, discover, initialize, tool_done, tool_list, tool_refused};
pub use version::{Era, LEGACY, LEGACY_DEFAULT, MODERN, SUPPORTED};
