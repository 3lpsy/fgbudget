use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use anyhow::Context;

/// The lock file inside the data directory. It stays empty; only the lock on it matters.
pub(crate) const LOCK_FILE: &str = "server.lock";

/// The one writer of a data directory, for as long as this is held. The kernel releases the
/// lock when the process ends, however it ends.
#[derive(Debug)]
pub struct DataDirLock {
    _file: File,
}

/// Takes the data directory for writing: `serve` and `declared apply` both do, so a second
/// one refuses instead of writing budgets the first has open. Advisory, and never waited for.
pub fn lock_data_dir(data_dir: &Path) -> anyhow::Result<DataDirLock> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join(LOCK_FILE))
        .context("could not open the data directory's lock file")?;
    match file.try_lock() {
        Ok(()) => Ok(DataDirLock { _file: file }),
        Err(TryLockError::WouldBlock) => anyhow::bail!(
            "the data directory is in use by another fgbudget-server (serve or declared \
             apply): stop it first"
        ),
        Err(TryLockError::Error(error)) => {
            Err(error).context("could not lock the data directory's lock file")
        }
    }
}
