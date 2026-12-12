//! One inbox item as a card with its answers, shared by the inbox page and the budget's rail,
//! and one proposal as a card with what it would change.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod always;
mod answer;
mod card;
mod categorize;
mod clash;
mod duplicate;
mod filing;
mod proposal;
mod proposal_rows;
mod proposal_undo;
mod proposal_words;
mod receipt;
mod rescan;
mod splits;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use always::clash_words;
pub use card::InboxCard;
pub use clash::{Clash, clash, is_move};
pub use filing::{filed_toast, held};
pub use proposal::{MOVED, ProposalCard};
pub use proposal_rows::ProposalRows;
pub use proposal_undo::proposal_undo_toast;
pub use proposal_words::{more_words, row_label, side_words, skip_words, when_words, where_words};
pub use rescan::{RESCAN_MAX, RescanButton};
pub use splits::receipt_splits;
