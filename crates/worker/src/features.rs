use std::time::Duration;

use chrono::{DateTime, Utc};
use fgbudget_activity::Features;
use fgbudget_orm::bank_connection::Status;
use fgbudget_queries::{find_file, list_bank_connections};

use crate::schedule::is_due;
use crate::{Worker, WorkerError};

pub use fgbudget_worker_api::RunRequest;

impl Worker {
    /// Which optional parts are on, from what this worker was built with and whether its
    /// schedule runs. The one place these switches are worked out; what the worker cannot
    /// know (tracing, browser monitoring) is added by `Features::observed`.
    pub fn features(&self) -> Features {
        let inbox = self.services.inbox.settings();
        let categorizer = self.services.inbox.is_model_backed();
        Features {
            worker: self.board().is_scheduled,
            bank_sync: self.services.bank.is_some(),
            categorizer,
            model: self.settings.model.clone().filter(|_| categorizer),
            auto_apply: inbox.auto_apply,
            auto_confidence: inbox.auto_confidence,
            sure_confidence: inbox.sure_confidence,
            mail: self.services.mail.is_some(),
            reference: self.services.reference.is_some(),
            backups: self.settings.backup.is_some(),
            ..Features::default()
        }
    }

    /// How long until a requested run would ask a bank of this file: none when a connection
    /// is due now and inside its day of requests, or the file has none to ask.
    async fn manual_wait(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Duration>, WorkerError> {
        let rows = list_bank_connections(&self.db, file_id).await?;
        let mut shortest: Option<Duration> = None;
        for row in rows {
            if Status::parse(&row.status) == Status::NeedsReconnect {
                continue;
            }
            let left = if is_due(&row, &self.settings, true, at) {
                // Due, but a sync that the day's request limit refuses is a wait as well.
                match self.limit_wait(&row.id, at).await? {
                    Some(wait) => wait,
                    None => return Ok(None),
                }
            } else {
                let last = row.last_attempt_at;
                let since = last.and_then(|last| (at - last).to_std().ok());
                self.settings
                    .manual_gap
                    .saturating_sub(since.unwrap_or_default())
            };
            shortest = Some(shortest.map_or(left, |known| known.min(left)));
        }
        Ok(shortest)
    }

    /// How long the bridge's daily request limit keeps a connection from syncing, if at all.
    async fn limit_wait(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Duration>, WorkerError> {
        let Some(bank) = &self.services.bank else {
            return Ok(None);
        };
        let retry_at = bank.sync_wait(connection_id, at).await?;
        Ok(retry_at.map(|retry_at| (retry_at - at).to_std().unwrap_or_default()))
    }

    /// "Sync now" with its answer: starts a requested run unless one is in flight or every
    /// connection is inside the manual gap, which a run would only skip.
    pub async fn request_run(
        self: &std::sync::Arc<Self>,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RunRequest, WorkerError> {
        let file = find_file(&self.db, file_id).await?;
        let file = file.filter(|file| !file.deleted);
        let file = file.ok_or(WorkerError::NotFound)?;
        if self.is_running(&file.id) {
            return Ok(RunRequest::Running);
        }
        if let Some(wait) = self.manual_wait(&file.id, at).await? {
            return Ok(RunRequest::Waiting(wait));
        }
        Ok(if self.run_now(&file.id).await? {
            RunRequest::Started
        } else {
            RunRequest::Running
        })
    }
}
