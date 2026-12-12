//! The background worker: bank sync, received mail, inbox upkeep and the recurring pass for
//! every budget file, on a schedule or on request, and the services the HTTP handlers call.

mod attention;
mod backup;
mod bank_notices;
mod build;
mod control;
mod declared;
mod features;
mod feed_notices;
mod handle;
mod limit;
mod line;
mod mail;
mod notify;
mod range;
mod recurring;
mod report;
mod run;
mod schedule;
mod seed;
mod settings;
mod status;
mod upkeep;
mod worker;

pub use backup::BackupPlan;
pub use build::model_endpoint;
pub use control::Control;
pub use declared::Declared;
pub use features::RunRequest;
pub use fgbudget_activity::Features;
pub use fgbudget_worker_api::WorkerError;
pub use handle::WorkerHandle;
pub use recurring::RecurringStep;
pub use run::RunSummary;
pub use settings::{BankSeed, WorkerSettings};
pub use status::{FileJobStatus, FileStatus, Job, JobResult, JobStatus};
pub use upkeep::Pruned;
pub use worker::{Services, Worker};

#[cfg(test)]
mod tests;
