use fgbudget_actual_math::InvalidMonth;
use fgbudget_actual_queries::{InvalidDate, QueryError};
use sea_orm::DbErr;

/// Why no changes were built. Messages name the rule, never budget data.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// The input broke a rule on its own.
    #[error("{0}")]
    Invalid(&'static str),
    /// A row the input names does not exist or is deleted.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The input is valid but the budget's state forbids it, as upstream forbids it.
    #[error("{0}")]
    Refused(&'static str),
    #[error(transparent)]
    Query(#[from] QueryError),
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
}

impl From<InvalidMonth> for ChangeError {
    fn from(_: InvalidMonth) -> Self {
        Self::Invalid("month is outside the calendar")
    }
}

impl From<InvalidDate> for ChangeError {
    fn from(_: InvalidDate) -> Self {
        Self::Invalid("date is outside the calendar")
    }
}
