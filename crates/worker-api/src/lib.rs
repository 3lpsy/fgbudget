//! What the HTTP layer sees of the background worker: its job states, its errors and the
//! `WorkerControl` the server hands it, so that layer never builds against the worker.

mod control;
mod error;
mod run;
mod status;

pub use control::WorkerControl;
pub use error::WorkerError;
pub use run::RunRequest;
pub use status::{FileJobStatus, FileStatus, Job, JobResult, JobStatus};
