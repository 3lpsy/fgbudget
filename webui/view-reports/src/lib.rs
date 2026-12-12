//! `/reports`: where the money went by category over the months, and the plan against what
//! was actually spent.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod overview;
mod page;
mod ranking;
mod spans;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::ReportsPage;
