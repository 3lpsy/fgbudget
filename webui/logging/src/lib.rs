//! Browser logging and the opt-in monitoring (RUM) lifecycle.

mod console;
mod report;
mod rum;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use console::init;
pub use log::{debug, error, info, trace, warn};
pub use rum::use_rum;
