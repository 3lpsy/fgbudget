use std::sync::Arc;

use chrono::Utc;
use fgbudget_queries::find_file;
use fgbudget_writes::local_day;
use tokio::task::JoinHandle;

use crate::{Job, Worker, WorkerError};

/// The running scheduler. Dropping it leaves the scheduler running; `shutdown` stops it.
pub struct WorkerHandle {
    worker: Arc<Worker>,
    task: JoinHandle<()>,
}

impl WorkerHandle {
    /// Tells every run to stop after its current step and waits for the scheduler to end.
    pub async fn shutdown(self) {
        self.worker.stop.send_replace(true);
        self.worker.board().is_scheduled = false;
        if let Err(error) = self.task.await {
            self.worker.report(Job::Schedule, None, Utc::now(), &error);
        }
        tracing::info!("worker stopped");
    }
}

impl Worker {
    /// Starts the scheduler on the runtime. The server applied the declared budgets as it
    /// started, so the daily job begins with the next day.
    pub fn start(self: &Arc<Self>) -> WorkerHandle {
        let today = local_day(self.settings.timezone, Utc::now());
        {
            let mut board = self.board();
            board.is_scheduled = true;
            board.declared_day = Some(today.to_string());
        }
        tracing::info!(
            poll_interval_secs = self.settings.poll_interval.as_secs(),
            sync_interval_secs = self.settings.sync_interval.as_secs(),
            bank_sync = self.services.bank.is_some(),
            declared = self.services.declared.is_some(),
            "worker started"
        );
        WorkerHandle {
            worker: Arc::clone(self),
            task: tokio::spawn(Arc::clone(self).schedule()),
        }
    }

    /// "Run now", for `POST /api/v1/bank-connections/sync`: starts a requested run of one
    /// file in the background and answers at once. False when a run of it is already in
    /// flight, which will do the same work. It works whether or not the scheduler runs.
    pub async fn run_now(self: &Arc<Self>, file_id: &str) -> Result<bool, WorkerError> {
        let file = find_file(&self.db, file_id)
            .await?
            .filter(|file| !file.deleted);
        let file = file.ok_or(WorkerError::NotFound)?;
        if self.is_running(&file.id) {
            return Ok(false);
        }
        let worker = Arc::clone(self);
        tokio::spawn(async move {
            let Ok(_slot) = worker.slots.acquire().await else {
                return;
            };
            let run = worker.run_file(&file.id, true, Utc::now());
            crate::line::run_unit(&file.id).run(run).await;
        });
        Ok(true)
    }
}
