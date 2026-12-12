//! What is shown instead of the app while nobody is signed in, or the server is not answering.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod first;
mod gate;
mod leave;

pub use first::FirstBudget;
pub use gate::{Checking, SignInGate, Unreachable};
