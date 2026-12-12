mod always;
mod apply;
mod bar;
mod state;
mod toggle;

pub(crate) use apply::done_toast;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use apply::{always_after, count_line, is_transfer_pair, verb};
pub use bar::SelectBar;
pub(crate) use state::use_selection_provider;
pub use state::{Selection, ranged, toggled, use_selection, use_selection_here};
pub use toggle::SelectToggle;
