//! Settling an answer where a sheet or page that may have gone while it was asked can show it.
use dioxus::prelude::*;

/// Sets a signal of a sheet or page that may have gone while its write ran. False when it has.
pub(crate) fn put<T: 'static>(mut signal: Signal<T>, value: T) -> bool {
    match signal.try_write() {
        Ok(mut slot) => {
            *slot = value;
            true
        }
        Err(_) => false,
    }
}
