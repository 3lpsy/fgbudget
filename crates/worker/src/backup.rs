use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Utc};
use fgbudget_backup::{BACKUPS_DIR, BackupError, Snapshot, Source, newest, prune, snapshot};
use fgbudget_trace_context::Operation;

use crate::line::job_unit;
use crate::report::Words;
use crate::{Job, Worker};

/// The snapshots the worker writes under `<data_dir>/backups`. None in the settings: none
/// are written and the directory is never made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupPlan {
    pub data_dir: PathBuf,
    /// How long after the newest snapshot the next one is written.
    pub interval: Duration,
    /// How many snapshots stay.
    pub keep: usize,
}

impl Worker {
    /// Writes a snapshot now and removes the ones past `keep`. None when backups are off.
    pub async fn backup_now(&self, at: DateTime<Utc>) -> Option<Result<Snapshot, BackupError>> {
        let plan = self.settings.backup.as_ref()?;
        let parent = plan.data_dir.join(BACKUPS_DIR);
        let source = Source {
            data_dir: &plan.data_dir,
            db: &self.db,
        };
        let written = match snapshot(source, &parent, at).await {
            Ok(written) => written,
            Err(error) => return Some(Err(error)),
        };
        // Only once the new one is whole do old ones go.
        Some(prune(&parent, plan.keep).await.map(|_| written))
    }

    /// Writes a snapshot when the newest one on disk is older than the interval. The disk is
    /// the memory, so a restart neither skips a snapshot nor writes one early.
    pub(crate) async fn backup_due(&self, at: DateTime<Utc>) {
        let Some(plan) = &self.settings.backup else {
            return;
        };
        let last = match newest(&plan.data_dir.join(BACKUPS_DIR)).await {
            Ok(last) => last,
            Err(error) => return self.report(Job::Backup, None, at, &error),
        };
        let interval = chrono::TimeDelta::from_std(plan.interval).unwrap_or(chrono::TimeDelta::MAX);
        let due = last.and_then(|last| last.checked_add_signed(interval));
        if due.is_some_and(|due| at < due) {
            self.board().next_backup = due;
            return;
        }
        let written = job_unit(Operation::WorkerBackup).run(self.backup_now(at));
        match written.await {
            Some(Ok(written)) => {
                self.board().next_backup = at.checked_add_signed(interval);
                if written.unpacked.is_empty() {
                    self.done(Job::Backup, at);
                }
                // The snapshot stands; each budget it could not pack is said by name.
                for file in &written.unpacked {
                    let why = Words("the snapshot was written without this budget packed");
                    self.fail(Job::Backup, Some(file.as_str()), at, &why);
                    self.notify_unpacked(file);
                }
            }
            Some(Err(error)) => self.report(Job::Backup, None, at, &error),
            None => {}
        }
    }
}
