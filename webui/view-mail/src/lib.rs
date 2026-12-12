//! `/mail`, `/mail/:id` and `/mail/rules`: forwarded receipts and order mail, what was read of
//! each and what became of it, and the rules that sort mail before it is read.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod account;
mod bar;
mod body;
mod candidates;
mod choices;
mod detail;
mod edit;
mod edit_draft;
mod head;
mod list;
mod page;
mod paste;
mod read;
mod rows;
mod rule_conditions;
mod rule_draft;
mod rule_row;
mod rule_sheet;
mod rule_test;
mod rules;
mod summary;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use detail::MailMessagePage;
pub use page::MailPage;
pub use rules::MailRulesPage;
