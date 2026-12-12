//! `/categories/groups/:id`: one category group's month, its categories, its year against
//! the plan and its transactions.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod activity;
mod figures;
mod head;
mod order;
mod page;
mod period;
mod table;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::CategoryGroupPage;
