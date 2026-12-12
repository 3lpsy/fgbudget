//! The web UI's HTTP client driving the real server over a loopback socket: every method of
//! the `Backend` traits, so the two sides of `docs/internal/API.md` cannot drift apart.
mod server;
mod transport;

pub use server::{Client, Household};
pub use transport::HttpTransport;
