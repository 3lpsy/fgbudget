use fgbudget_actual_math::{Month, MonthBudget, compute};
use sea_orm::ConnectionTrait;

use super::input::budget_input;
use super::range::budget_range;
use crate::{Date, QueryError};

/// The figures of every month `first` through `last`, computed from `first` on.
pub async fn budget_months<C: ConnectionTrait>(
    db: &C,
    first: Month,
    last: Month,
) -> Result<Vec<MonthBudget>, QueryError> {
    if first > last {
        return Err(QueryError::Invalid("first month is after last month"));
    }
    Ok(compute(&budget_input(db, first, last).await?)?)
}

/// One month as a client shows it on `today`: computed from the start of the budget range.
pub async fn budget_month<C: ConnectionTrait>(
    db: &C,
    month: Month,
    today: Date,
) -> Result<MonthBudget, QueryError> {
    let range = budget_range(db, today).await?;
    let mut months = budget_months(db, range.first.min(month), month).await?;
    months
        .pop()
        .ok_or(QueryError::Invalid("first month is after last month"))
}
