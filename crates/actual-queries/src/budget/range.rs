use fgbudget_actual_math::{InvalidMonth, Month};
use sea_orm::ConnectionTrait;

use crate::statement::statement;
use crate::{Date, QueryError};

// Upstream's createAllBudgets: deleted transactions count, split parts do not. Clients refuse a
// date before 1995 (server/aql/schema-helpers.ts), so an earlier one is no client's and is
// left out: it must not make every read compute centuries of months.
const EARLIEST: &str = "SELECT MIN(date) FROM transactions WHERE isChild = 0 AND date >= 19950101";
const MONTHS_BEFORE: i32 = 3;
const MONTHS_AFTER: i32 = 12;

/// The months a client keeps budget rows for, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetRange {
    pub first: Month,
    pub last: Month,
}

impl BudgetRange {
    pub fn months(self) -> impl Iterator<Item = Month> {
        self.first.through(self.last)
    }
}

/// From three months before the earliest transaction or `today`'s month, whichever is earlier,
/// to twelve months after `today`'s. The figures of a month depend on where this range starts.
pub async fn budget_range<C: ConnectionTrait>(
    db: &C,
    today: Date,
) -> Result<BudgetRange, QueryError> {
    let current = today.budget_month()?;
    let row = db.query_one_raw(statement(EARLIEST, Vec::new())).await?;
    let earliest: Option<i64> = match row {
        Some(row) => row.try_get_by_index(0)?,
        None => None,
    };
    // A date no client writes is left to the current month rather than failing every read.
    let start = earliest
        .and_then(|date| Date::from_yyyymmdd(date).ok())
        .and_then(|date| date.budget_month().ok())
        .map_or(current, |month| month.min(current));
    Ok(BudgetRange {
        first: shift_month(start, -MONTHS_BEFORE)?,
        last: shift_month(current, MONTHS_AFTER)?,
    })
}

/// `month` moved by `delta` months.
pub fn shift_month(month: Month, delta: i32) -> Result<Month, InvalidMonth> {
    let index = i64::from(month.year()) * 12 + i64::from(month.month()) - 1 + i64::from(delta);
    let year = u32::try_from(index.div_euclid(12)).map_err(|_| InvalidMonth)?;
    let month = u32::try_from(index.rem_euclid(12) + 1).map_err(|_| InvalidMonth)?;
    Month::new(year, month)
}
