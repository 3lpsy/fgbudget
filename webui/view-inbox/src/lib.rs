//! `/inbox`: what waits for a person. Transactions to categorize, receipts to split by,
//! possible duplicates, and the changes proposed for approval.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod always;
mod bar;
mod confirm;
mod controls;
mod feed;
mod page;
mod proposal_bar;
mod proposal_confirm;
mod proposal_desk;
mod proposal_words;
mod sift;
mod ticks;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::InboxPage;
