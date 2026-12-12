use chrono::{DateTime, Utc};

/// A connection's requests to the bridge in the last 24 hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestUsage {
    pub count: u32,
    pub last_at: Option<DateTime<Utc>>,
    /// When the oldest counted request leaves the 24 hours and one more fits.
    pub frees_at: Option<DateTime<Utc>>,
    /// The server's `max_daily_requests`.
    pub limit: u32,
}
