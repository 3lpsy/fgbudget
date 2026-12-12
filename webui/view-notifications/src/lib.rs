//! `/notifications`: what happened in the background, and what to do next.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod actions;
mod advice;
mod bar;
mod detail;
mod group;
mod group_view;
mod item;
mod page;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::NotificationsPage;
