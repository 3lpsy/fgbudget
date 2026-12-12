use std::error::Error;

use chrono::{DateTime, Days, NaiveTime, Utc};
use fgbudget_utils::error_chain;
use fgbudget_writes::local_day;

use crate::status::{Board, JobResult};
use crate::{FileJobStatus, FileStatus, Job, JobStatus, Worker};

const MAX_MESSAGE_CHARS: usize = 300;

/// A failure that is plain words, where no error value exists.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub(crate) struct Words(pub &'static str);

impl Worker {
    pub(crate) fn board(&self) -> std::sync::MutexGuard<'_, Board> {
        self.board
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A job ran to its end.
    pub(crate) fn done(&self, job: Job, at: DateTime<Utc>) {
        self.board().record(job, at, JobResult::Ok);
    }

    /// A step of one budget file's run ended well: the job's status and the file's own.
    pub(crate) fn done_for(&self, job: Job, file: &str, at: DateTime<Utc>) {
        let mut board = self.board();
        board.record(job, at, JobResult::Ok);
        board.record_file(file, job, at, true);
    }

    /// The one place a background failure goes: the log, the job's status and the notices
    /// feed. `file` is the budget file it happened for, when there is one.
    pub(crate) fn report(
        &self,
        job: Job,
        file: Option<&str>,
        at: DateTime<Utc>,
        error: &(dyn Error + 'static),
    ) {
        self.fail(job, file, at, error);
        self.notify(job, file);
    }

    /// A failure that files its own notice: the log and the job's status only.
    pub(crate) fn fail(
        &self,
        job: Job,
        file: Option<&str>,
        at: DateTime<Utc>,
        error: &(dyn Error + 'static),
    ) {
        // With its causes: the outermost message alone rarely says what broke.
        let chain = error_chain(error);
        tracing::error!(job = job.name(), budget_id = file, error = %chain, "worker job failed");
        let message: String = error.to_string().chars().take(MAX_MESSAGE_CHARS).collect();
        let mut board = self.board();
        board.record(job, at, JobResult::Failed(message));
        if let Some(file) = file {
            board.record_file(file, job, at, false);
        }
    }

    fn is_configured(&self, job: Job) -> bool {
        match job {
            Job::Schedule | Job::Inbox | Job::Prune => true,
            Job::BankSync => self.services.bank.is_some(),
            Job::Mail => self.services.mail.is_some(),
            Job::Recurring => self.services.recurring.is_some(),
            Job::BankSeed => self.services.bank.is_some() && self.settings.seed.is_wanted(),
            Job::Declared => self.services.declared.is_some(),
            Job::Backup => self.settings.backup.is_some(),
        }
    }

    /// The first moment of the day after `at` in the configured zone, when the daily
    /// jobs are due again.
    fn next_day(&self, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let today = local_day(self.settings.timezone, at);
        let tomorrow = today.checked_add_days(Days::new(1))?;
        let start = tomorrow.and_time(NaiveTime::MIN);
        let start = start
            .and_local_timezone(self.settings.timezone)
            .earliest()?;
        Some(start.with_timezone(&Utc))
    }

    /// Every job: whether it is on, how its last run ended and when it runs next. Cheap: it
    /// reads memory only.
    pub fn status(&self) -> Vec<JobStatus> {
        let board = self.board();
        let status = |job: Job| {
            let enabled = board.is_scheduled && self.is_configured(job);
            let next_run = match job {
                _ if !enabled => None,
                Job::BankSeed => None,
                Job::Declared | Job::Prune => self.next_day(Utc::now()),
                Job::Backup => board.next_backup.or(board.next_pass),
                _ => board.next_pass,
            };
            let last = board.last(job);
            JobStatus {
                job,
                enabled,
                last_run: last.map(|(at, _)| *at),
                last_result: last.map(|(_, result)| result.clone()),
                next_run,
            }
        };
        Job::ALL.into_iter().map(status).collect()
    }
}

impl Worker {
    /// One budget file's steps: whether a run is in flight, how each step last ended and when
    /// the next pass is due. Cheap: it reads memory only, and says nothing a budget holds.
    pub fn file_status(&self, file_id: &str) -> FileStatus {
        let running = self.is_running(file_id);
        let board = self.board();
        let next_run = board.next_pass.filter(|_| board.is_scheduled);
        let step = |job: Job| {
            let last = board.file_last(file_id, job);
            FileJobStatus {
                job,
                last_run: last.map(|(at, _)| at),
                last_ok: last.map(|(_, is_ok)| is_ok),
                next_run,
            }
        };
        let configured = Job::PER_FILE
            .into_iter()
            .filter(|job| self.is_configured(*job));
        FileStatus {
            running,
            jobs: configured.map(step).collect(),
        }
    }
}
