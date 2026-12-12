//! The backend every page talks to, the session, and what a finished write tells the rest
//! of the app.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod api;
#[cfg(target_arch = "wasm32")]
mod events;
mod proposals;
mod provider;
mod returned;
mod session;
mod session_work;
mod signed_out;
mod toast;
mod views;
mod write;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use api::{Api, SessionState, sleep, use_api};
pub use provider::{BackendProvider, BackendSource};
pub use returned::is_hidden;
pub use toast::{Toast, ToastAction};
pub use views::{use_last_month, use_views};
pub use write::{Write, use_write};
