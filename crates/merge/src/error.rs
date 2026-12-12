use fgbudget_changes::ChangeError;
use fgbudget_merge_policy::Refusal;
use fgbudget_open_budgets::RegistryError;
use fgbudget_queries::QueryError;

/// Why nothing was merged or split apart. Messages name the rule, never budget data.
#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    /// The policy refuses the pair: 400 for a client, 409 when `Refusal::is_conflict`.
    #[error(transparent)]
    Refused(#[from] Refusal),
    /// The input broke a rule: 400 for a client.
    #[error("{0}")]
    Invalid(&'static str),
    /// No such transaction, or no standing merge to split apart: 404 for a client.
    #[error("{0} not found")]
    NotFound(&'static str),
    /// The budget's state forbids it: 409 for a client.
    #[error("{0}")]
    Conflict(&'static str),
    #[error("a stored merge record could not be read")]
    Snapshot,
    #[error(transparent)]
    Query(#[from] QueryError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Budget(#[from] fgbudget_actual_queries::QueryError),
    /// A budget error that is not about the input.
    #[error(transparent)]
    Change(ChangeError),
}

impl From<ChangeError> for MergeError {
    fn from(error: ChangeError) -> Self {
        match error {
            ChangeError::Invalid(rule) => Self::Invalid(rule),
            ChangeError::NotFound(what) => Self::NotFound(what),
            ChangeError::Refused(why) => Self::Conflict(why),
            other => Self::Change(other),
        }
    }
}
