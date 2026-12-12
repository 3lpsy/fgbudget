use chrono::{DateTime, Utc};
use fgbudget_bank_sync::{BankSyncError, SyncSummary};
use fgbudget_inbox::{DuplicatePair, Maintained};
use fgbudget_mail_intake::MailSummary;
use fgbudget_orm::bank_connection::{self, Status};
use fgbudget_queries::list_bank_connections;
use fgbudget_recurring_upkeep::Kept;
use fgbudget_trace_context::{Operation, operation, operation_result};

use crate::bank_notices::Reads;
use crate::schedule::is_due;
use crate::{Job, Worker};

/// What one run of one budget file did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunSummary {
    pub file_id: String,
    /// One summary per connection that was asked.
    pub syncs: Vec<SyncSummary>,
    pub duplicates_opened: u32,
    /// None when mail does not go to this file or is off.
    pub mail: Option<MailSummary>,
    pub inbox: Maintained,
    /// None when recurring items are off or the pass was not due.
    pub recurring: Option<Kept>,
    /// Steps that stopped on an error. Each is logged; the other steps still ran.
    pub failed_steps: u32,
}

impl Worker {
    /// One run of a file: due bank syncs (`requested` shortens the wait to the manual gap),
    /// possible duplicates, mail, the inbox, then the recurring pass when due. None while
    /// another run of the file is in flight. A failed step is logged and counted; later ones
    /// still run.
    pub async fn run_file(
        &self,
        file_id: &str,
        requested: bool,
        at: DateTime<Utc>,
    ) -> Option<RunSummary> {
        let _running = self.begin(file_id)?;
        let started = std::time::Instant::now();
        let mut summary = RunSummary {
            file_id: file_id.to_owned(),
            ..RunSummary::default()
        };
        let banks = self.sync_banks(requested, at, &mut summary);
        operation(Operation::WorkerBankSync, banks).await;
        if !self.is_stopping() {
            let mail = self.take_mail(at, &mut summary);
            operation(Operation::WorkerMail, mail).await;
        }
        if !self.is_stopping() {
            let upkeep = self.services.inbox.maintain(file_id, at);
            match operation_result(Operation::WorkerInbox, upkeep).await {
                Ok(maintained) => {
                    self.categorizer_checked(file_id, &maintained).await;
                    summary.inbox = maintained;
                    self.done_for(Job::Inbox, file_id, at);
                }
                Err(error) => self.failed(&mut summary, Job::Inbox, at, &error),
            }
        }
        if !self.is_stopping() {
            self.keep_recurring(requested, at, &mut summary).await;
        }
        summary.log(requested, started);
        Some(summary)
    }

    pub(crate) fn failed(
        &self,
        summary: &mut RunSummary,
        job: Job,
        at: DateTime<Utc>,
        error: &(dyn std::error::Error + 'static),
    ) {
        self.report(job, Some(&summary.file_id), at, error);
        summary.failed_steps += 1;
    }

    async fn due(
        &self,
        file_id: &str,
        requested: bool,
        at: DateTime<Utc>,
    ) -> Vec<bank_connection::Model> {
        let rows = list_bank_connections(&self.db, file_id)
            .await
            .unwrap_or_default();
        rows.into_iter()
            // A connection that needs a person is not asked again until it is linked again.
            .filter(|row| Status::parse(&row.status) != Status::NeedsReconnect)
            .filter(|row| is_due(row, &self.settings, requested, at))
            .collect()
    }

    async fn sync_banks(&self, requested: bool, at: DateTime<Utc>, summary: &mut RunSummary) {
        let Some(bank) = &self.services.bank else {
            return;
        };
        for connection in self.due(&summary.file_id, requested, at).await {
            if self.is_stopping() {
                return;
            }
            match bank.sync_connection(&connection.id, at).await {
                Ok(sync) => {
                    self.done_for(Job::BankSync, &summary.file_id, at);
                    self.report_duplicates(&sync, at, summary).await;
                    summary.syncs.push(sync);
                }
                Err(BankSyncError::Busy) => {}
                // Over its day of requests: skipped until the bridge allows more, not failed.
                Err(BankSyncError::RequestLimit { retry_at }) => {
                    self.limit_reached(&summary.file_id, &connection.id, retry_at);
                }
                Err(error) => self.failed(summary, Job::BankSync, at, &error),
            }
        }
        let reads: Reads = summary
            .syncs
            .iter()
            .map(|sync| (sync.connection_id.clone(), sync.refused_host.clone()))
            .collect();
        self.settle_banks(&summary.file_id, &reads).await;
        if !summary.syncs.is_empty() {
            self.settle_feeds(bank, &summary.file_id).await;
        }
    }

    async fn report_duplicates(
        &self,
        sync: &SyncSummary,
        at: DateTime<Utc>,
        summary: &mut RunSummary,
    ) {
        let pairs: Vec<DuplicatePair> = sync
            .near_misses
            .iter()
            .map(|near| DuplicatePair {
                bank_transaction: near.bank_transaction.clone(),
                entered_transaction: near.entered_transaction.clone(),
                is_transfer: near.is_transfer,
            })
            .collect();
        if pairs.is_empty() {
            return;
        }
        match self
            .services
            .inbox
            .open_duplicates(&sync.file_id, &pairs, at)
            .await
        {
            Ok(opened) => summary.duplicates_opened += opened,
            Err(error) => self.failed(summary, Job::Inbox, at, &error),
        }
    }
}
