//! How fgbudget's own services write to a budget and tell it the time: the one call that
//! applies built changes, and the conversions between the clock and a budget's days.

mod apply;
mod file;
mod moment;

pub use apply::apply_changes;
pub use chrono_tz::Tz;
pub use file::{FileError, live_file};
pub use moment::{day_of, local_day, millis_of, naive_day, now_of};

#[cfg(test)]
mod tests;
