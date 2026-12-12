use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

const DEFAULT_CACHE_MIB: u32 = 8;
const DEFAULT_BUSY_TIMEOUT_MS: u64 = 5_000;
/// A household has a handful of budgets.
const DEFAULT_OPEN_BUDGETS: usize = 16;
const DEFAULT_IDLE_CLOSE_SECS: u64 = 900;

/// The `[storage]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StorageFile {
    pub sync_every_commit: Option<bool>,
    pub cache_mib: Option<u32>,
    pub mmap_mib: Option<u32>,
    pub busy_timeout_ms: Option<u64>,
    pub open_budgets: Option<usize>,
    pub idle_close_secs: Option<u64>,
}

/// The `[storage]` settings: how the SQLite files are opened and how many budgets stay open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Storage {
    /// Flush to disk at every commit. Off, a power cut can lose the last commits.
    pub sync_every_commit: bool,
    /// Page cache of each connection.
    pub cache_mib: u32,
    /// How much of each file is read through a memory map; 0 for none.
    pub mmap_mib: u32,
    /// How long a statement waits for another writer before it fails.
    pub busy_timeout_ms: u64,
    /// Budgets kept open between requests; one more closes the least recently used.
    pub open_budgets: usize,
    /// A budget nobody used for this long is closed; 0 for never.
    pub idle_close_secs: u64,
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            sync_every_commit: true,
            cache_mib: DEFAULT_CACHE_MIB,
            mmap_mib: 0,
            busy_timeout_ms: DEFAULT_BUSY_TIMEOUT_MS,
            open_budgets: DEFAULT_OPEN_BUDGETS,
            idle_close_secs: DEFAULT_IDLE_CLOSE_SECS,
        }
    }
}

pub(crate) fn resolve(file: StorageFile, env: &Env) -> Result<Storage, ConfigError> {
    Ok(Storage {
        sync_every_commit: env.setting(
            "FGBUDGET_STORAGE_SYNC_EVERY_COMMIT",
            file.sync_every_commit,
            true,
        )?,
        cache_mib: env.number(
            "FGBUDGET_STORAGE_CACHE_MIB",
            file.cache_mib,
            DEFAULT_CACHE_MIB,
            1..=1024,
        )?,
        mmap_mib: env.number("FGBUDGET_STORAGE_MMAP_MIB", file.mmap_mib, 0, 0..=4096)?,
        busy_timeout_ms: env.number(
            "FGBUDGET_STORAGE_BUSY_TIMEOUT_MS",
            file.busy_timeout_ms,
            DEFAULT_BUSY_TIMEOUT_MS,
            100..=60_000,
        )?,
        open_budgets: env.number(
            "FGBUDGET_STORAGE_OPEN_BUDGETS",
            file.open_budgets,
            DEFAULT_OPEN_BUDGETS,
            1..=1024,
        )?,
        idle_close_secs: env.number(
            "FGBUDGET_STORAGE_IDLE_CLOSE_SECS",
            file.idle_close_secs,
            DEFAULT_IDLE_CLOSE_SECS,
            0..=86_400,
        )?,
    })
}
