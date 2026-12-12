//! `/accounts`: every account with its balance and how its bank link is doing.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod access;
mod add;
mod apart;
mod banks;
mod closed;
mod edit;
mod groups;
mod link_load;
mod link_rows;
mod link_states;
mod links;
mod open;
mod page;
mod plan;
mod range;
mod range_result;
mod range_words;
mod reconcile;
mod refusal;
mod requests;
mod row;
mod status;
mod sync;
mod sync_note;
mod token;
mod wait;
mod write;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use page::AccountsPage;
