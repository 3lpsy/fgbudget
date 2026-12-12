//! `/payees`: the people and shops money goes to and comes from.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod merge;
mod page;
mod sheet;
mod sift;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::PayeesPage;
