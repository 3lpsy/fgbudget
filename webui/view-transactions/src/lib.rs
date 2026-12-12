//! `/transactions` and `/accounts/:id`: every transaction, or one account's, with search and
//! filters. Rows open in the shared sheet.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod filters;
mod ignored;
mod page;
mod sort;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::TransactionsPage;
