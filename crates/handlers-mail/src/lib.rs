//! Received mail: what `/mail` answers, and the proposals mail asks a person for.

pub mod assign;
pub mod attachment;
pub mod bulk;
pub mod create;
pub mod data;
pub mod delete;
pub(crate) mod detail;
pub mod get;
mod mark;
pub mod page;
pub mod patch;
pub mod post;
pub mod rules;
pub mod settings;
pub mod summary;
pub mod undo;
pub mod wish;

pub use mark::mark_mail;
