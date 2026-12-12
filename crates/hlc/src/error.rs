use crate::MAX_DRIFT_MS;

/// The string is not the canonical 46-character form, or the time is past year 9999.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("timestamp is not valid")]
pub struct InvalidTimestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("node id must be 1 to 16 hex digits")]
pub struct InvalidNodeId;

/// Why `send` or `recv` refused to advance the clock. The messages are upstream's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClockError {
    /// The local clock is further ahead of wall time than the drift limit.
    #[error("maximum clock drift exceeded {logical} {wall} {MAX_DRIFT_MS}")]
    SendDrift { logical: u64, wall: u64 },
    /// The remote timestamp, or the merged clock, is too far ahead of wall time.
    #[error("maximum clock drift exceeded")]
    RecvDrift,
    #[error("timestamp counter overflow")]
    Overflow,
    /// Upstream has no such case: it would print a year that breaks the string layout.
    #[error("wall time is past year 9999")]
    WallRange,
}

impl ClockError {
    /// Upstream's `ClockDriftError`, which a client reports as sync error `clock-drift`.
    pub fn is_drift(&self) -> bool {
        matches!(self, Self::SendDrift { .. } | Self::RecvDrift)
    }
}
