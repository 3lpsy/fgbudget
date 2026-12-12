//! `/rules`: what happens to a transaction on its way in, as conditions and actions.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod action;
mod condition;
mod draft;
mod editor;
mod list;
mod page;
mod parts;
mod recurring;
mod sentences;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::RulesPage;
