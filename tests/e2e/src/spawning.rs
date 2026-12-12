//! One lock for every child this process starts and for writing an executable it will start.
use std::sync::{Mutex, MutexGuard, PoisonError};

static SPAWNING: Mutex<()> = Mutex::new(());

/// Held while a child is forked or the candidate's copy is open for writing. A fork in one
/// thread inherits every descriptor of the process until it execs, so a copy another thread
/// has open for writing would make that copy's own start fail with "Text file busy".
pub(crate) fn spawning() -> MutexGuard<'static, ()> {
    // The lock guards no data, so a journey that panicked while holding it broke nothing.
    SPAWNING.lock().unwrap_or_else(PoisonError::into_inner)
}
