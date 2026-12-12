//! `/`: one month of the budget. To budget, the savings goal, and every group and category
//! with what was budgeted, spent and is left.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod allocation;
mod band;
mod category_sheet;
mod distribution;
mod goal;
mod hold;
mod logic;
mod move_sheet;
mod page;
mod rail;
mod table;
mod uncategorized;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::BudgetPage;
