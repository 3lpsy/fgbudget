//! `/categories/:id`: one category's month, its year against the plan, its transactions,
//! the payees most of it goes to and the rules that file into it.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod activity;
mod head;
mod ledger;
mod page;
mod period;
mod side;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::CategoryPage;
