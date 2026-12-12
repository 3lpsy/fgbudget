//! Snapshots of a data directory: a consistent `server.db`, every budget's blob and every
//! budget packed for download, written beside a running server without a lock.

mod error;
mod names;
mod place;
mod snapshot;

pub use error::BackupError;
pub use names::{BACKUPS_DIR, newest, prune};
pub use snapshot::{Snapshot, Source, snapshot};
