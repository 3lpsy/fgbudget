use fgbudget_actual_math::{InvalidMonth, MathError};
use sea_orm::DbErr;

use crate::InvalidDate;

/// Why a read failed. No variant carries budget data.
#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    /// The input broke a rule. The message names the rule, never the value.
    #[error("{0}")]
    Invalid(&'static str),
    /// The budget is kept in a way fgbudget does not implement. The message says which.
    #[error("{0}")]
    Unsupported(&'static str),
    #[error(transparent)]
    Math(#[from] MathError),
    #[error(transparent)]
    Month(#[from] InvalidMonth),
    #[error(transparent)]
    Date(#[from] InvalidDate),
}
