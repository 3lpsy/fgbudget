//! `/assistant`: a chat that reads the budget and files proposals for a person to approve.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod chat;
mod composer;
mod list;
mod page;
mod talk;
mod thread;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::AssistantPage;
