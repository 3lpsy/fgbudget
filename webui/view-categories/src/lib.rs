//! `/categories`: every group and category of the budget with this month's figures, and the
//! way to make, rename, move, reorder, hide, delete and merge them.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod list;
mod open;
mod order;
mod page;
mod rows;
mod sheets;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::CategoriesPage;
