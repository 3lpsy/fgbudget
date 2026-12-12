//! `/settings`: who shares the budget, the API keys, the bank links, how categories are
//! suggested, what the server is doing, the way to the activity log, the version and the way
//! out.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod categorization;
mod config;
mod features;
mod formatting;
mod keys;
mod mcp;
mod mint;
mod page;
mod sections;
mod server;
mod server_words;
mod setting;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::SettingsPage;
