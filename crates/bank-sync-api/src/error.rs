use chrono::{DateTime, Utc};
use fgbudget_actual_queries::InvalidDate;
use fgbudget_changes::ChangeError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_sealed::SealError;
use fgbudget_writes::FileError;

/// Why a bank sync call did nothing. A bank that fails during a sync is not one of these: it
/// becomes the connection's status and the sync's summary.
#[derive(Debug, thiserror::Error)]
pub enum BankSyncError {
    /// The input broke a rule. The message names the rule, never the value.
    #[error("{0}")]
    Invalid(&'static str),
    /// No such file, connection, link or budget account.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The bridge refused the setup token, or what it answered could not be used.
    #[error("the bank bridge refused the setup token: {0}")]
    Refused(String),
    /// The bridge could not be asked; nothing was claimed or changed.
    #[error("the bank bridge could not be reached: {0}")]
    Unreachable(String),
    /// A named range covers more days than one read of the bridge may.
    #[error("the range is longer than {max_days} days")]
    RangeTooLong { max_days: u32 },
    /// This connection is syncing right now.
    #[error("the connection is already syncing")]
    Busy,
    #[error(transparent)]
    Seal(#[from] SealError),
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    /// The connection used its day of requests to the bridge, which was not asked. The
    /// read fits again at `retry_at`, when the oldest counted request leaves the window.
    #[error("the bank bridge's daily request limit is reached")]
    RequestLimit { retry_at: DateTime<Utc> },
}

impl From<FileError> for BankSyncError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::NotFound => Self::NotFound("budget file"),
            FileError::Query(error) => Self::Query(error),
        }
    }
}

impl From<InvalidDate> for BankSyncError {
    fn from(_: InvalidDate) -> Self {
        Self::Invalid("date is outside the calendar")
    }
}

impl From<fgbudget_merge::MergeError> for BankSyncError {
    fn from(error: fgbudget_merge::MergeError) -> Self {
        use fgbudget_merge::MergeError;
        match error {
            MergeError::Refused(_) => Self::Invalid("the transactions cannot be merged"),
            MergeError::Invalid(rule) => Self::Invalid(rule),
            MergeError::NotFound(what) => Self::NotFound(what),
            MergeError::Conflict(why) => Self::Invalid(why),
            MergeError::Snapshot => Self::Invalid("a merge record could not be written"),
            MergeError::Query(error) => Self::Query(error),
            MergeError::Registry(error) => Self::Registry(error),
            MergeError::Budget(error) => Self::Budget(error),
            MergeError::Change(error) => Self::Change(error),
        }
    }
}
