use std::fmt;

use crate::date::{DAY_MS, civil_from_days};
use crate::{InvalidTimestamp, NodeId};

/// The counter is four hex digits on the wire.
pub const MAX_COUNTER: u16 = u16::MAX;
/// How far a clock may run ahead of wall time, upstream's `maxDrift`.
pub const MAX_DRIFT_MS: u64 = 5 * 60 * 1000;
/// 9999-12-31T23:59:59.999Z. A later time would not print in 24 characters.
pub const MAX_MILLIS: u64 = 253_402_300_799_999;

/// One point of the hybrid clock. Field order makes the derived ordering equal to the ordering
/// of the printed strings, which is what peers and SQLite compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    millis: u64,
    counter: u16,
    node: NodeId,
}

impl Timestamp {
    /// Upstream's `Timestamp.zero`.
    pub const ZERO: Self = Self {
        millis: 0,
        counter: 0,
        node: NodeId::ZERO,
    };

    pub fn new(millis: u64, counter: u16, node: NodeId) -> Result<Self, InvalidTimestamp> {
        if millis > MAX_MILLIS {
            return Err(InvalidTimestamp);
        }
        Ok(Self {
            millis,
            counter,
            node,
        })
    }

    /// Milliseconds since the Unix epoch.
    pub fn millis(&self) -> u64 {
        self.millis
    }

    pub fn counter(&self) -> u16 {
        self.counter
    }

    pub fn node(&self) -> NodeId {
        self.node
    }
}

/// The canonical 46 characters: ISO time in UTC with milliseconds, upper-case hex counter, node.
impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = civil_from_days(self.millis / DAY_MS);
        let ms = self.millis % DAY_MS;
        let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z-{:04X}-{}",
            ms % 1000,
            self.counter,
            self.node
        )
    }
}
