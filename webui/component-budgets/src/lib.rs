//! The budget that is open and the way to another: the sidebar and the More page show it.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod switcher;

pub use switcher::BudgetSwitcher;
