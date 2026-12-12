use fgbudget_actual_math::{Month, SumRow};
use sea_orm::ConnectionTrait;

use crate::QueryError;
use crate::statement::statement;

// Upstream's sum-amount cell (server/budget/base.ts) for every category and month at once:
// live rows through the category mapping, parts not parents, on-budget accounts only.
const SUMS: &str = "SELECT t.category, t.date / 100, SUM(t.amount) \
     FROM v_transactions_internal_alive t \
     LEFT JOIN accounts a ON a.id = t.account \
     WHERE t.date >= ? AND t.date <= ? AND t.category IS NOT NULL AND a.offbudget = 0 \
     GROUP BY t.category, t.date / 100 \
     ORDER BY 2, 1";

/// Spending and income per category and month, `first` through `last`: what the budget's
/// spent and received figures add up, and the series a report draws. Deleted categories keep
/// their rows here; the month view ignores them as the client does.
pub async fn category_month_sums<C: ConnectionTrait>(
    db: &C,
    first: Month,
    last: Month,
) -> Result<Vec<SumRow>, QueryError> {
    if first > last {
        return Err(QueryError::Invalid("first month is after last month"));
    }
    let from = i64::from(first.to_yyyymm()) * 100 + 1;
    let to = i64::from(last.to_yyyymm()) * 100 + 31;
    let rows = db
        .query_all_raw(statement(SUMS, vec![from.into(), to.into()]))
        .await?;
    let mut sums = Vec::with_capacity(rows.len());
    for row in rows {
        // A date no client writes (a thirteenth month) is in no month's sum, as in the client.
        let Ok(month) = Month::from_yyyymm(row.try_get_by_index(1)?) else {
            continue;
        };
        sums.push(SumRow {
            category: row.try_get_by_index(0)?,
            month,
            amount: row.try_get_by_index::<Option<i64>>(2)?.unwrap_or_default(),
        });
    }
    Ok(sums)
}
