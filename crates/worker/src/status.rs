use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use fgbudget_orm::bank_connection::Status;

pub use fgbudget_worker_api::{FileJobStatus, FileStatus, Job, JobResult, JobStatus};

/// The most budget files whose runs are remembered; past it a new file's are not.
const MAX_REMEMBERED_FILES: usize = 4096;

/// What the worker remembers about its jobs. In memory only: a restart starts it empty.
#[derive(Debug, Default)]
pub(crate) struct Board {
    pub(crate) is_scheduled: bool,
    pub(crate) next_pass: Option<DateTime<Utc>>,
    /// The day the declared budgets were last applied for, as `YYYY-MM-DD`.
    pub(crate) declared_day: Option<String>,
    /// The day old records were last pruned for.
    pub(crate) pruned_day: Option<String>,
    /// When the next snapshot is due, as the last look at the disk said.
    pub(crate) next_backup: Option<DateTime<Utc>>,
    /// The connections last seen in a bad state with the code each was filed under, so each
    /// is filed once when it enters one.
    /// Empty after a restart: the feed's open notice then says what was filed already.
    pub(crate) bad_connections: HashMap<String, (Status, &'static str)>,
    last: HashMap<Job, (DateTime<Utc>, JobResult)>,
    /// Per budget file: when each step last ended and whether it went well.
    files: HashMap<String, HashMap<Job, (DateTime<Utc>, bool)>>,
}

impl Board {
    pub(crate) fn record(&mut self, job: Job, at: DateTime<Utc>, result: JobResult) {
        self.last.insert(job, (at, result));
    }

    pub(crate) fn last(&self, job: Job) -> Option<&(DateTime<Utc>, JobResult)> {
        self.last.get(&job)
    }

    /// Remembers how a step of one file's run ended. Only the per-file steps are kept.
    pub(crate) fn record_file(&mut self, file: &str, job: Job, at: DateTime<Utc>, is_ok: bool) {
        let is_known = self.files.contains_key(file);
        if !Job::PER_FILE.contains(&job) || (!is_known && self.files.len() >= MAX_REMEMBERED_FILES)
        {
            return;
        }
        let steps = self.files.entry(file.to_owned()).or_default();
        steps.insert(job, (at, is_ok));
    }

    pub(crate) fn file_last(&self, file: &str, job: Job) -> Option<(DateTime<Utc>, bool)> {
        self.files.get(file)?.get(&job).copied()
    }

    /// Forgets every file that is not among `kept`, so the memory follows the files there are.
    pub(crate) fn keep_files(&mut self, kept: &HashSet<&str>) {
        self.files.retain(|file, _| kept.contains(file.as_str()));
    }
}
