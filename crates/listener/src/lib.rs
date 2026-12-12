//! The server's accept loop: HTTP/1 connections under a cap, each closed when its client is
//! slow to send a request or idles between requests, and drained on stop.

mod connection;
mod limits;
mod pulse;
mod serve;
#[cfg(test)]
mod tests;

pub use limits::Limits;
pub use serve::serve;
