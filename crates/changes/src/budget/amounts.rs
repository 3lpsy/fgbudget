use fgbudget_actual_math::Month;
use fgbudget_actual_queries::{Date, budget_range};
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::cells::Cells;
use crate::base::{ChangeError, ensure_amount, flag, live_category, text};

/// Upstream's `setBudget`. Rows: the month's `zero_budgets` row, `amount` updated or the
/// row inserted with `month` and `category`.
pub async fn set_budget_amount<C: ConnectionTrait>(
    db: &C,
    month: Month,
    category: &str,
    amount: i64,
) -> Result<Vec<Change>, ChangeError> {
    ensure_amount(amount)?;
    live_category(db, category).await?;
    let cells = Cells::load(db, &[category]).await?;
    Ok(vec![cells.set_amount(month, category, amount)])
}

/// Upstream's `setCategoryCarryover`: the rollover flag (auto hold, on an income category)
/// for `month` and every later month the client keeps. Rows: one `zero_budgets` row per
/// month, `carryover` updated or the row inserted; the month is sent as the text `YYYYMM`,
/// as upstream sends it.
pub async fn set_carryover<C: ConnectionTrait>(
    db: &C,
    today: Date,
    month: Month,
    category: &str,
    carryover: bool,
) -> Result<Vec<Change>, ChangeError> {
    live_category(db, category).await?;
    let range = budget_range(db, today).await?;
    if month > range.last {
        return Err(ChangeError::Invalid(
            "month is after the last month the budget keeps",
        ));
    }
    let cells = Cells::load(db, &[category]).await?;
    let changes = month.through(range.last).map(|month| {
        let yyyymm = text(month.to_yyyymm().to_string());
        cells.write(
            month,
            category,
            yyyymm,
            vec![("carryover", flag(carryover))],
        )
    });
    Ok(changes.collect())
}
