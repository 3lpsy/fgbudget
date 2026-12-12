mod actions;
mod pair;
mod rows;
mod sheet;
mod state;
mod undo;

pub(crate) use actions::MergeActions;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use actions::split_line;
pub use pair::MergePair;
pub use rows::MergeSide;
pub(crate) use rows::RowMarks;
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use rows::{off_line, where_line};
pub(crate) use sheet::MergeSheet;
pub(crate) use state::use_merger_provider;
pub use state::{Merger, use_merger};
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use undo::back_line;
pub use undo::{linked_toast, merged_toast};
