//! The sheets that manage categories and groups: make one, rename, move, hide, delete or
//! merge, and the savings goal of a group. `words` says what a change does before it is made.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod edit;
mod goal;
mod group;
mod new;
mod remove;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use edit::CategoryEditSheet;
pub use goal::GroupGoalSheet;
pub use group::GroupEditSheet;
pub use new::{NewCategorySheet, NewGroupSheet};
pub use words::{DECLARED, DECLARED_ORDER, EDITED_HERE, counted};
