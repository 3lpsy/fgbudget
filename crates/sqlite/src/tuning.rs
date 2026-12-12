use std::sync::OnceLock;
use std::time::Duration;

use sea_orm::sqlx::sqlite::{SqliteConnectOptions, SqliteSynchronous};

/// When SQLite waits for the disk. `Full` survives a power cut with every commit; `Normal`
/// can lose the last commits of the server database and, rarely, damage a live copy, which is
/// then rebuilt from the blob and the log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Synchronous {
    #[default]
    Full,
    Normal,
}

/// What every connection is opened with, beside what its own file needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    pub synchronous: Synchronous,
    /// The page cache of each connection. A live copy has one connection, the server database
    /// a few.
    pub cache_mib: u32,
    /// How much of a file is read through a memory map; 0 reads through the page cache only.
    pub mmap_mib: u32,
    /// How long a statement waits for another connection's lock before it fails.
    pub busy_timeout: Duration,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            synchronous: Synchronous::Full,
            cache_mib: 8,
            mmap_mib: 0,
            busy_timeout: Duration::from_secs(5),
        }
    }
}

static TUNING: OnceLock<Tuning> = OnceLock::new();

/// Sets the tuning of every database opened from now on. Once, at start, before any is
/// opened: false when it was set before, and the first setting stays.
pub fn set_tuning(tuning: Tuning) -> bool {
    TUNING.set(tuning).is_ok()
}

/// The tuning in force: what was set, or the defaults.
pub fn tuning() -> Tuning {
    TUNING.get().copied().unwrap_or_default()
}

/// The options with the process tuning on them. Sorts and temporary indexes stay in memory:
/// the server never builds one larger than a budget.
pub fn tuned(options: SqliteConnectOptions) -> SqliteConnectOptions {
    tuned_with(options, tuning())
}

pub(crate) fn tuned_with(options: SqliteConnectOptions, tuning: Tuning) -> SqliteConnectOptions {
    let synchronous = match tuning.synchronous {
        Synchronous::Full => SqliteSynchronous::Full,
        Synchronous::Normal => SqliteSynchronous::Normal,
    };
    // A negative cache size is in KiB; a positive one would count pages.
    let cache_kib = u64::from(tuning.cache_mib) * 1024;
    let mmap_bytes = u64::from(tuning.mmap_mib) * 1024 * 1024;
    options
        .busy_timeout(tuning.busy_timeout)
        .synchronous(synchronous)
        .pragma("cache_size", format!("-{cache_kib}"))
        .pragma("mmap_size", mmap_bytes.to_string())
        .pragma("temp_store", "memory")
}
