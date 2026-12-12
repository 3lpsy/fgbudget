//! A budget's reference documents in `server.db`: text a person supplied, its lifespan, the
//! passages a model's question may carry, and the jobs run over it. No model, no budget.

mod context;
mod dates;
mod document;
mod documents;
mod error;
mod job;
mod jobs;
mod lifespan;
mod page;
mod passages;
mod ranking;
mod retention;
mod text;

#[cfg(test)]
mod tests;

pub use context::{ContextSettings, ContextSource, Lookup, Picked, Shelf};
pub use dates::NumericDates;
pub use document::{Document, DocumentEdit, NewDocument, Source};
pub use documents::{
    Counts, count_documents, delete_document, find_document, insert_document, update_document,
};
pub use error::ReferenceError;
pub use job::{
    DecidedBy, Finished, Job, JobCounts, JobFailure, JobResult, JobRule, JobScope, JobState,
    MAX_ENTRY_CHARS, MAX_RESULTS,
};
pub use jobs::{
    MAX_LISTED_JOBS, NewJob, document_jobs, fail_job, find_job, finish_job, insert_job,
    interrupt_job, interrupt_running,
};
pub use lifespan::{DocumentState, Lifespan};
pub use page::{DocumentPage, page_documents};
pub use passages::{MAX_PASSAGE_CHARS, Passage, Query, best, passages};
pub use retention::prune_documents;
pub use text::{
    CleanText, MAX_FILE_NAME_CHARS, MAX_TERM_CHARS, MAX_TERMS, MAX_TITLE_CHARS, clean_file_name,
    clean_terms, clean_text, clean_title, clean_upload_name,
};
