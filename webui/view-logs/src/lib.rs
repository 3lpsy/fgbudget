//! `/logs`: the server's log, for its admins.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod filters;
mod list;
mod offset;
mod page;
mod range;
mod row;
mod sheet;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::LogsPage;
