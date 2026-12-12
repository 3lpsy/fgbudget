//! The app shell: sidebar on a desktop, bottom tab bar on a phone, the top line with the
//! month switcher, the sync indicator, the people and the toasts.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod bottom;
mod drawer;
mod entries;
mod shell;
mod sidebar;
mod status;
mod top;
mod watch;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use shell::Shell;
