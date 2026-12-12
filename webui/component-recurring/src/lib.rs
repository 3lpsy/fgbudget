//! What other pages show of recurring items: a category's commitments in a month with
//! "Budget it", and a transaction's link to its item or the way to make it recurring.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod commitment;
mod make;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use commitment::{RecurringCommitmentBlock, is_short, wanted};
pub use make::{TransactionRecurring, cadence_named, is_makeable};
