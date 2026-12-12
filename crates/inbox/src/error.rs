use fgbudget_actual_queries::InvalidDate;
use fgbudget_changes::ChangeError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_writes::FileError;

/// Why an inbox call did nothing. Messages name the rule, never budget data.
#[derive(Debug, thiserror::Error)]
pub enum InboxError {
    /// The input broke a rule: 400 for a client.
    #[error("{0}")]
    Invalid(&'static str),
    /// The answer does not fit the item's kind: 400 for a client.
    #[error("that answer does not fit this item")]
    Mismatch,
    /// No such file, no such item, or the item was already answered: 404 for a client.
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    /// The merge path refused or failed: a client gets what a merge through the API would.
    #[error(transparent)]
    Merge(#[from] fgbudget_merge::MergeError),
    /// The message a receipt came from could not be updated.
    #[error(transparent)]
    Mail(#[from] fgbudget_mail::MailError),
    #[error("stored inbox data could not be read")]
    Payload,
    /// A budget error that is not about the input.
    #[error(transparent)]
    Change(ChangeError),
}

impl From<ChangeError> for InboxError {
    fn from(error: ChangeError) -> Self {
        match error {
            ChangeError::Invalid(message) | ChangeError::Refused(message) => Self::Invalid(message),
            ChangeError::NotFound(what) => Self::NotFound(what),
            other => Self::Change(other),
        }
    }
}

impl From<FileError> for InboxError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::NotFound => Self::NotFound("budget file"),
            FileError::Query(error) => Self::Query(error),
        }
    }
}

impl From<InvalidDate> for InboxError {
    fn from(_: InvalidDate) -> Self {
        Self::Invalid("date is outside the calendar")
    }
}
