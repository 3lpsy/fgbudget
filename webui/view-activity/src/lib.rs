//! `/settings/activity`: what proposals and changes to recurring items did to the budget, for
//! its admins.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod page;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::ActivityPage;
