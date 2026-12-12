use chrono::{DateTime, Utc};
use fgbudget_activity::jobs;

/// The things the worker does, each switched on by its own settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Job {
    /// The pass over every budget file that runs the per-file steps after it.
    Schedule,
    BankSync,
    /// Received mail taken in from its bucket and read.
    Mail,
    /// Inbox upkeep, the model's suggestions included.
    Inbox,
    /// The recurring pass: detection and the move of paid next dates.
    Recurring,
    /// The connection and the account links a deployment seeds from its settings.
    BankSeed,
    /// The daily re-apply of the declared budgets.
    Declared,
    /// The daily delete of old answered inbox items.
    Prune,
    /// The snapshots of the data directory under `backups/`.
    Backup,
}

impl Job {
    pub const ALL: [Self; 9] = [
        Self::Schedule,
        Self::BankSync,
        Self::Mail,
        Self::Inbox,
        Self::Recurring,
        Self::BankSeed,
        Self::Declared,
        Self::Prune,
        Self::Backup,
    ];

    /// The steps of one budget file's run, which a status page shows per budget.
    pub const PER_FILE: [Self; 4] = [Self::BankSync, Self::Mail, Self::Inbox, Self::Recurring];

    pub fn name(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::BankSync => "bank_sync",
            Self::Mail => "mail",
            Self::Inbox => "inbox",
            Self::Recurring => "recurring",
            Self::BankSeed => "bank_seed",
            Self::Declared => "declared",
            Self::Prune => "prune",
            Self::Backup => "backup",
        }
    }

    /// The job as the status page names it.
    pub fn status_name(self) -> &'static str {
        match self {
            Self::Schedule => jobs::SCHEDULE,
            Self::BankSync => jobs::BANK_SYNC,
            Self::Mail => jobs::MAIL,
            Self::Inbox => jobs::INBOX,
            Self::Recurring => jobs::RECURRING,
            Self::BankSeed => jobs::BANK_SEED,
            Self::Declared => jobs::DECLARED_DAILY,
            Self::Prune => jobs::RECORD_RETENTION,
            Self::Backup => jobs::BACKUP,
        }
    }
}

/// How a job's last run ended. A failure carries the error's message, which names rules and
/// settings, never their values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobResult {
    Ok,
    Failed(String),
}

/// One job, for a status page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobStatus {
    pub job: Job,
    /// Whether the settings switch it on and the scheduler is running.
    pub enabled: bool,
    pub last_run: Option<DateTime<Utc>>,
    pub last_result: Option<JobResult>,
    /// None for a job that is off or runs once at start.
    pub next_run: Option<DateTime<Utc>>,
}

/// One step of one budget file's run, for a status page. Times and outcomes only: the
/// failure's message stays in the log and the notices feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileJobStatus {
    pub job: Job,
    pub last_run: Option<DateTime<Utc>>,
    pub last_ok: Option<bool>,
    /// None while the schedule is off: the file then runs only on request.
    pub next_run: Option<DateTime<Utc>>,
}

/// One budget file's jobs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStatus {
    /// A run of the file is in flight.
    pub running: bool,
    /// The steps this server is set up to take, in the order a run takes them.
    pub jobs: Vec<FileJobStatus>,
}
