use std::cell::Cell;

thread_local! {
    static IN_FLIGHT: Cell<u32> = const { Cell::new(0) };
}

/// Whether any fetch of a `use_backend_resource` is under way, so a poll can wait for the
/// page to land instead of cancelling what it is loading.
pub fn is_any_loading() -> bool {
    IN_FLIGHT.with(|count| count.get() > 0)
}

/// Counts one fetch while it lives: dropped when it lands or is cancelled.
pub(crate) struct Flight;

impl Flight {
    pub(crate) fn start() -> Self {
        IN_FLIGHT.with(|count| count.set(count.get().saturating_add(1)));
        Self
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        IN_FLIGHT.with(|count| count.set(count.get().saturating_sub(1)));
    }
}
