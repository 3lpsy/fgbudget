use fgbudget_mail::MailError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_receipts::store::StoreError;
use fgbudget_writes::FileError;

/// Why a mail step or action failed. Nothing of a message is repeated.
#[derive(Debug, thiserror::Error)]
pub enum MailIntakeError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("not found")]
    NotFound,
    /// The message or its transaction is not in a state that allows this.
    #[error("{0}")]
    Conflict(&'static str),
    #[error("mail store: {0}")]
    Store(#[from] StoreError),
    #[error(transparent)]
    Mail(#[from] MailError),
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Change(#[from] fgbudget_changes::ChangeError),
}

impl From<FileError> for MailIntakeError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::NotFound => Self::NotFound,
            FileError::Query(error) => Self::Query(error),
        }
    }
}
