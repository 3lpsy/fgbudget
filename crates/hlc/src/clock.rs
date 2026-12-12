use crate::{ClockError, MAX_DRIFT_MS, MAX_MILLIS, Timestamp};

impl Timestamp {
    /// The timestamp for a new local message, with `self` as the clock and `now` as wall time
    /// in milliseconds. The caller stores the result as its clock; an error changes nothing.
    pub fn send(&self, now: u64) -> Result<Timestamp, ClockError> {
        ensure_wall_in_range(now)?;
        let millis = self.millis().max(now);
        let counter = if millis == self.millis() {
            u32::from(self.counter()) + 1
        } else {
            0
        };
        if millis - now > MAX_DRIFT_MS {
            return Err(ClockError::SendDrift {
                logical: millis,
                wall: now,
            });
        }
        self.advanced(millis, counter)
    }

    /// Merges a remote timestamp into the clock `self` and returns the new clock. A message
    /// from this clock's own node is accepted, as upstream does.
    pub fn recv(&self, message: &Timestamp, now: u64) -> Result<Timestamp, ClockError> {
        ensure_wall_in_range(now)?;
        let (local, remote) = (self.millis(), message.millis());
        if remote.saturating_sub(now) > MAX_DRIFT_MS {
            return Err(ClockError::RecvDrift);
        }
        let millis = local.max(now).max(remote);
        let (local_counter, remote_counter) =
            (u32::from(self.counter()), u32::from(message.counter()));
        let counter = if millis == local && millis == remote {
            local_counter.max(remote_counter) + 1
        } else if millis == local {
            local_counter + 1
        } else if millis == remote {
            remote_counter + 1
        } else {
            0
        };
        if millis - now > MAX_DRIFT_MS {
            return Err(ClockError::RecvDrift);
        }
        self.advanced(millis, counter)
    }

    fn advanced(&self, millis: u64, counter: u32) -> Result<Timestamp, ClockError> {
        let counter = u16::try_from(counter).map_err(|_| ClockError::Overflow)?;
        Timestamp::new(millis, counter, self.node()).map_err(|_| ClockError::WallRange)
    }
}

// The clock and the message are valid already, so wall time is the only way past year 9999.
fn ensure_wall_in_range(now: u64) -> Result<(), ClockError> {
    if now > MAX_MILLIS {
        return Err(ClockError::WallRange);
    }
    Ok(())
}
