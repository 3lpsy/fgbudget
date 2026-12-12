//! Where a budget file lives on disk: the uploaded blob, the live copy and scratch space.

mod file_id;
mod store;
#[cfg(test)]
mod tests;

pub use file_id::{FileId, InvalidFileId};
pub use store::{Area, FileStore};
