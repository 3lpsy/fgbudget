use std::time::Duration;

/// How long a connection may keep the server waiting for a request, and how many may be open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A new connection must have sent its first request's headers by then.
    pub header_read_timeout: Duration,
    /// After an answer, the next request's headers must have arrived by then.
    pub keep_alive_timeout: Duration,
    /// Connections open at once, at least one; the next is accepted when one closes.
    pub max_connections: u32,
}
