use fgbudget_hlc::{ClockError, Timestamp};

/// The next local timestamp. Upstream's counter overflows after 65536 messages in one
/// millisecond; a server batch can be larger, so it moves on to the next millisecond instead.
pub(super) fn next(clock: &Timestamp, now: u64) -> Result<Timestamp, ClockError> {
    match clock.send(now) {
        Err(ClockError::Overflow) => clock.send(clock.millis() + 1),
        sent => sent,
    }
}
