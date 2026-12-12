use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[worker]` settings: the background task set that syncs banks, takes mail in and keeps
/// the inbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerConfig {
    /// Off: nothing runs on its own; the services still answer requests.
    pub enabled: bool,
    /// How often every budget file is looked at.
    pub poll_interval_secs: u64,
    /// Up to this much is added to each wait, so runs do not line up.
    pub jitter_secs: u64,
    /// How many budget files are worked on at once.
    pub concurrency: usize,
    /// Answered inbox items older than this are deleted, once a day.
    pub records_max_age_days: u32,
}

/// The `[worker]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WorkerFile {
    pub enabled: Option<bool>,
    pub poll_interval_secs: Option<u64>,
    pub jitter_secs: Option<u64>,
    pub concurrency: Option<usize>,
    pub records_max_age_days: Option<u32>,
}

pub(crate) fn resolve(file: WorkerFile, env: &Env) -> Result<WorkerConfig, ConfigError> {
    Ok(WorkerConfig {
        enabled: env.setting("FGBUDGET_WORKER_ENABLED", file.enabled, false)?,
        poll_interval_secs: env.number(
            "FGBUDGET_WORKER_POLL_INTERVAL_SECS",
            file.poll_interval_secs,
            300,
            30..=86_400,
        )?,
        jitter_secs: env.number(
            "FGBUDGET_WORKER_JITTER_SECS",
            file.jitter_secs,
            60,
            0..=3600,
        )?,
        concurrency: env.number("FGBUDGET_WORKER_CONCURRENCY", file.concurrency, 2, 1..=16)?,
        records_max_age_days: env.number(
            "FGBUDGET_WORKER_RECORDS_MAX_AGE_DAYS",
            file.records_max_age_days,
            400,
            30..=3650,
        )?,
    })
}
