use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[backup]` settings: snapshots the worker writes under `<data_dir>/backups`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupConfig {
    /// Off: no snapshot is written and no `backups` directory is made. Needs the worker.
    pub enabled: bool,
    /// How long after the newest snapshot the next one is written.
    pub interval_secs: u64,
    /// How many snapshots stay; older ones are removed after a new one is whole.
    pub keep: usize,
}

/// The `[backup]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BackupFile {
    pub enabled: Option<bool>,
    pub interval_secs: Option<u64>,
    pub keep: Option<usize>,
}

pub(crate) fn resolve(file: BackupFile, env: &Env) -> Result<BackupConfig, ConfigError> {
    Ok(BackupConfig {
        enabled: env.setting("FGBUDGET_BACKUP_ENABLED", file.enabled, false)?,
        interval_secs: env.number(
            "FGBUDGET_BACKUP_INTERVAL_SECS",
            file.interval_secs,
            86_400,
            3600..=2_592_000,
        )?,
        keep: env.number("FGBUDGET_BACKUP_KEEP", file.keep, 3, 1..=100)?,
    })
}
