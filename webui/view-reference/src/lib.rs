//! `/reference`, `/reference/:id` and `/reference/jobs/:id`: the documents a household keeps
//! for categorizing, what a job and a question read of each, and the jobs run over them.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod add;
mod choices;
mod document;
mod draft;
mod edit;
mod fields;
mod head;
mod job;
mod job_draft;
mod job_sheet;
mod list;
mod page;
mod rows;
mod summary;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use document::ReferenceDocumentPage;
pub use job::ReferenceJobPage;
pub use page::ReferencePage;
