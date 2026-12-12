//! Transactions as a list, and the sheet that adds and edits one with the number pad.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod categorized;
mod draft;
mod editor;
mod fields;
mod ignore;
mod list;
mod merge;
mod period;
mod rebase;
mod select;
mod sheet;
mod splits;
mod suggest;
mod transfer;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use editor::{Editor, EditorProvider, use_editor};
pub use list::{TransactionList, TransactionRow, day_groups};
pub use merge::{MergePair, MergeSide, Merger, linked_toast, merged_toast, use_merger};
pub use period::{Period, count_line, total_line};
pub use select::{
    SelectBar, SelectToggle, Selection, ranged, toggled, use_selection, use_selection_here,
};
pub use suggest::{
    ReviewRow, SUGGEST_MOST, SuggestMany, SuggestReview, by_category, preticked, review_rows,
    use_can_suggest,
};
pub use transfer::TransferForm;
