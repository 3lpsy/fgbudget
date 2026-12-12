use std::path::PathBuf;
use std::time::Duration;

use fgbudget_config::Tz;

use crate::BackupPlan;

/// What a deployment seeds bank sync with when the worker starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankSeed {
    /// The budget file the connection and the links belong to.
    pub budget: Option<String>,
    /// A file holding a SimpleFIN setup token, read when the budget has no connection.
    pub setup_token_file: Option<PathBuf>,
    /// Bank account (its id or name at the bridge) to budget account name.
    pub links: Vec<(String, String)>,
}

impl BankSeed {
    pub(crate) fn is_wanted(&self) -> bool {
        self.setup_token_file.is_some() || !self.links.is_empty()
    }
}

/// When the worker runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerSettings {
    /// How often every budget file is looked at.
    pub poll_interval: Duration,
    /// Up to this much is added to each wait and to each connection's sync interval.
    pub jitter: Duration,
    /// How many budget files are worked on at once.
    pub concurrency: usize,
    /// How long after a sync attempt a connection is asked again on its own.
    pub sync_interval: Duration,
    /// The least time between two attempts on a connection, requested ones included.
    pub manual_gap: Duration,
    pub seed: BankSeed,
    /// The name of the model that suggests categories, for the settings screen.
    pub model: Option<String>,
    /// The zone whose days the daily jobs follow.
    pub timezone: Tz,
    /// Answered inbox items older than this are deleted.
    pub records_max_age_days: u32,
    /// Received mail's text and files older than this are deleted, with refused rows.
    pub mail_retention_days: u32,
    /// The snapshots to write; none when backups are off.
    pub backup: Option<BackupPlan>,
}

impl Default for WorkerSettings {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_secs(300),
            jitter: Duration::from_secs(60),
            concurrency: 2,
            sync_interval: Duration::from_secs(21_600),
            manual_gap: Duration::from_secs(900),
            seed: BankSeed::default(),
            model: None,
            timezone: Tz::UTC,
            records_max_age_days: 400,
            mail_retention_days: 90,
            backup: None,
        }
    }
}
