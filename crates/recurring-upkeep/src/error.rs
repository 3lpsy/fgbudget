use fgbudget_changes::ChangeError;
use fgbudget_open_budgets::RegistryError;
use fgbudget_queries::QueryError;
use fgbudget_recurring::RecurringError;

/// Why a recurring pass stopped. No variant carries budget data.
#[derive(Debug, thiserror::Error)]
pub enum UpkeepError {
    #[error(transparent)]
    Recurring(#[from] RecurringError),
    #[error(transparent)]
    Change(#[from] ChangeError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Server(#[from] QueryError),
    #[error("the budget's day is out of range")]
    Day,
}
