use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use fgbudget_activity::Features;
use fgbudget_bank_sync_api::{BankService, RangeInput, RangeSynced};
use fgbudget_inbox::Inbox;
use fgbudget_mail_intake::Mail;
use fgbudget_reference_jobs::ReferenceJobs;

use crate::{FileStatus, RunRequest, WorkerError};

/// The worker as the HTTP layer reaches it: the services it runs and the runs a person asks
/// for. Authorization is the caller's.
#[async_trait]
pub trait WorkerControl: Send + Sync {
    /// Bank sync, when this server has it.
    fn bank(&self) -> Option<&dyn BankService>;

    fn inbox(&self) -> &Arc<Inbox>;

    /// Received mail, when this server takes it in.
    fn mail(&self) -> Option<&Arc<Mail>>;

    /// Reference jobs, when this server runs them.
    fn reference(&self) -> Option<&Arc<ReferenceJobs>>;

    /// Which optional parts are on.
    fn features(&self) -> Features;

    /// How one budget file's jobs last went.
    fn file_status(&self, file_id: &str) -> FileStatus;

    /// "Sync now": starts a run of the file unless one is in flight or none would ask a bank.
    async fn request_run(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RunRequest, WorkerError>;

    /// A person's sync of a named range on one connection, and the duplicates it opened.
    async fn sync_bank_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        at: DateTime<Utc>,
    ) -> Result<RangeSynced, WorkerError>;
}
