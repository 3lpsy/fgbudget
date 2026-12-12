//! Hybrid logical clock timestamps as upstream formats and orders them. Pure: wall time is an
//! argument, and the clock's storage belongs to the caller.

mod clock;
mod date;
mod error;
mod node;
mod parse;
mod timestamp;

pub use error::{ClockError, InvalidNodeId, InvalidTimestamp};
pub use node::NodeId;
pub use timestamp::{MAX_COUNTER, MAX_DRIFT_MS, MAX_MILLIS, Timestamp};

#[cfg(test)]
mod tests;
