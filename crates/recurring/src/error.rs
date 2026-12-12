use fgbudget_actual_queries::QueryError as BudgetQueryError;
use fgbudget_queries::QueryError;

/// Why recurring items could not be read or planned. No variant carries budget data.
#[derive(Debug, thiserror::Error)]
pub enum RecurringError {
    #[error(transparent)]
    Budget(#[from] BudgetQueryError),
    #[error(transparent)]
    Server(#[from] QueryError),
    /// The input broke a rule; the message names the rule.
    #[error("{0}")]
    Invalid(&'static str),
    #[error("a stored suggestion could not be read")]
    Payload,
}
