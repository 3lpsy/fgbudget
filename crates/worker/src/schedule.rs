use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use fgbudget_orm::bank_connection;
use fgbudget_queries::list_synced_files;
use fgbudget_trace_context::Operation;
use tokio::task::JoinSet;

use crate::line::job_unit;
use crate::{Job, Worker, WorkerSettings};

/// A stable share of the jitter for one connection, so its syncs keep their own rhythm.
fn offset(id: &str, jitter: Duration) -> Duration {
    let hash = id.bytes().fold(0_u64, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    match jitter.as_secs() {
        0 => Duration::ZERO,
        secs => Duration::from_secs(hash % secs),
    }
}

/// Whether a connection may be asked now. On its own: `sync_interval` plus its jitter after
/// the last attempt, failed ones included, so a bank that is down is not hammered. On
/// request: the manual gap after it. Both keep one connection under the bridge's daily limit.
pub(crate) fn is_due(
    connection: &bank_connection::Model,
    settings: &WorkerSettings,
    requested: bool,
    at: DateTime<Utc>,
) -> bool {
    let Some(last) = connection.last_attempt_at else {
        return true;
    };
    let wait = if requested {
        settings.manual_gap
    } else {
        settings.sync_interval + offset(&connection.id, settings.jitter)
    };
    (at - last).to_std().is_ok_and(|since| since >= wait)
}

/// A random wait within the jitter. Without system randomness there is no jitter.
fn jitter(limit: Duration) -> Duration {
    let mut bytes = [0_u8; 8];
    if limit.is_zero() || getrandom::fill(&mut bytes).is_err() {
        return Duration::ZERO;
    }
    Duration::from_millis(
        u64::from_le_bytes(bytes) % u64::try_from(limit.as_millis()).unwrap_or(u64::MAX).max(1),
    )
}

impl Worker {
    /// One pass over every budget file, `concurrency` at a time. A file whose run is already
    /// in flight is skipped.
    pub(crate) async fn pass(self: &Arc<Self>) {
        let started = Utc::now();
        let files = match list_synced_files(&self.db).await {
            Ok(files) => files,
            Err(error) => return self.report(Job::Schedule, None, started, &error),
        };
        let kept = files.iter().map(|file| file.id.as_str()).collect();
        self.board().keep_files(&kept);
        let mut runs = JoinSet::new();
        for file in files {
            let worker = Arc::clone(self);
            runs.spawn(async move {
                let Ok(_slot) = worker.slots.acquire().await else {
                    return;
                };
                if !worker.is_stopping() {
                    let run = worker.run_file(&file.id, false, Utc::now());
                    crate::line::run_unit(&file.id).run(run).await;
                }
            });
        }
        let mut is_whole = true;
        while let Some(done) = runs.join_next().await {
            if let Err(error) = done {
                is_whole = false;
                self.report(Job::Schedule, None, started, &error);
            }
        }
        if is_whole {
            self.done(Job::Schedule, started);
        }
    }

    /// Waits for the next pass; false when told to stop instead.
    async fn is_time(&self, wait: Duration) -> bool {
        let mut stop = self.stop.subscribe();
        self.board().next_pass = Some(Utc::now() + wait);
        tokio::select! {
            _ = tokio::time::sleep(wait) => true,
            _ = stop.wait_for(|is_stopping| *is_stopping) => false,
        }
    }

    /// Seeds bank sync once, then runs passes until told to stop. A pass in flight finishes
    /// its current step first.
    pub(crate) async fn schedule(self: Arc<Self>) {
        // The first pass waits a little, so a restart loop does not ask the banks each time.
        let mut wait = jitter(self.settings.jitter);
        if !self.is_time(wait).await {
            return;
        }
        let seeded = job_unit(Operation::WorkerBankSeed).run(self.seed_bank(Utc::now()));
        seeded.await;
        loop {
            self.declared_daily(Utc::now()).await;
            self.prune_daily(Utc::now()).await;
            self.backup_due(Utc::now()).await;
            self.pass().await;
            wait = self.settings.poll_interval + jitter(self.settings.jitter);
            if !self.is_time(wait).await {
                break;
            }
        }
        self.board().next_pass = None;
    }
}
