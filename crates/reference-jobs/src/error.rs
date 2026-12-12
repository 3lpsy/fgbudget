use fgbudget_inbox::InboxError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_reference::ReferenceError;
use fgbudget_writes::FileError;

/// Why a job could not start or run. Messages name the rule, never budget or document text.
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    /// The request broke a rule: 400 for a client.
    #[error("{0}")]
    Invalid(&'static str),
    /// More transactions than a job may look at: 400, asking for a narrower scope.
    #[error("the range holds {found} transactions and a job looks at {most} at most; narrow it")]
    TooMany { found: u64, most: u32 },
    #[error(transparent)]
    Reference(#[from] ReferenceError),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    #[error(transparent)]
    Server(#[from] fgbudget_queries::QueryError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Inbox(#[from] InboxError),
    #[error(transparent)]
    Db(#[from] sea_orm::DbErr),
}
