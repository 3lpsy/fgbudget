use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use fgbudget_activity::Features;
use fgbudget_bank_sync::BankSyncHandle;
use fgbudget_bank_sync_api::{BankService, RangeInput, RangeSynced};
use fgbudget_inbox::Inbox;
use fgbudget_mail_intake::Mail;
use fgbudget_reference_jobs::ReferenceJobs;
use fgbudget_worker_api::WorkerControl;

use crate::{FileStatus, RunRequest, Worker, WorkerError};

/// The worker as the server hands it to the HTTP layer, behind `WorkerControl`, so that
/// layer never builds against this crate or bank sync.
pub struct Control {
    worker: Arc<Worker>,
    bank: Option<BankSyncHandle>,
}

impl Control {
    pub fn new(worker: Arc<Worker>) -> Self {
        let bank = worker.bank().cloned().map(BankSyncHandle);
        Self { worker, bank }
    }
}

#[async_trait]
impl WorkerControl for Control {
    fn bank(&self) -> Option<&dyn BankService> {
        self.bank.as_ref().map(|bank| bank as &dyn BankService)
    }

    fn inbox(&self) -> &Arc<Inbox> {
        self.worker.inbox()
    }

    fn mail(&self) -> Option<&Arc<Mail>> {
        self.worker.mail()
    }

    fn reference(&self) -> Option<&Arc<ReferenceJobs>> {
        self.worker.reference()
    }

    fn features(&self) -> Features {
        self.worker.features()
    }

    fn file_status(&self, file_id: &str) -> FileStatus {
        self.worker.file_status(file_id)
    }

    async fn request_run(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RunRequest, WorkerError> {
        self.worker.request_run(file_id, at).await
    }

    async fn sync_bank_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        at: DateTime<Utc>,
    ) -> Result<RangeSynced, WorkerError> {
        let worker = &self.worker;
        let synced = worker.sync_bank_range(file_id, connection_id, input, at);
        let (ranged, duplicates) = synced.await?;
        Ok(ranged.synced(duplicates))
    }
}
