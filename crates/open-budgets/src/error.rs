use fgbudget_actual_file::{BudgetFileError, UnpackError};
use fgbudget_queries::QueryError;
use fgbudget_sync_core::SyncError;
use sea_orm::DbErr;
use thiserror::Error;

/// Why a budget could not be opened, changed or packed.
#[derive(Debug, Error)]
pub enum RegistryError {
    /// The file was reset: it has no sync group, so no live copy, until a client uploads.
    #[error("the file has no sync group until it is uploaded again")]
    NeedsUpload,
    #[error("no blob is stored for the file")]
    NoBlob,
    #[error("the file's stored node id is not a node id")]
    NodeId,
    #[error("the budget is not open")]
    NotOpen,
    /// A reader that had to take the file alone found it deleted while it waited.
    #[error("the file was deleted")]
    Deleted,
    /// A peer whose clock runs ahead of the server's wrote the same cell last. Its write
    /// wins until wall time passes it, so the server's change would not show.
    #[error("a peer's later write overrides the change")]
    Superseded,
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    BudgetFile(#[from] BudgetFileError),
    #[error(transparent)]
    Query(#[from] QueryError),
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    #[error("budget store: {0}")]
    Io(#[from] std::io::Error),
}

impl RegistryError {
    /// What to tell a person when a clock ahead of the server's stopped their change: the
    /// one failure of a write that is theirs to mend. None for every other error.
    pub fn clock_ahead(&self) -> Option<&'static str> {
        match self {
            Self::Superseded => Some(
                "A device whose clock runs ahead of the server's changed this last, so the \
                 change was not made: correct that device's clock",
            ),
            // Upstream's limit: a clock taken from an upload or left by a wall clock that
            // stepped back. Stamping past it would make every client refuse the message.
            Self::Sync(SyncError::Clock(error)) if error.is_drift() => Some(
                "This budget's clock is ahead of the server's, so nothing can be changed \
                 until it catches up: check the clock of the device that uploaded it",
            ),
            _ => None,
        }
    }

    /// Why an uploaded zip was refused, when that is what this is: the uploader's fault.
    pub fn as_unpack(&self) -> Option<&UnpackError> {
        match self {
            Self::BudgetFile(BudgetFileError::Unpack(error)) => Some(error),
            _ => None,
        }
    }
}
