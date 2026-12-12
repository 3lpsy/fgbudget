use fgbudget_actual_math::Month;
use sea_orm::ConnectionTrait;

use crate::QueryError;
use crate::statement::statement;
use crate::transactions::UNCATEGORIZED;

/// What one month's rows without a category add up to. A month with none has no entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UncategorizedMonth {
    pub month: Month,
    /// The outflows, zero or negative: spending no category holds yet.
    pub spent: i64,
    pub spent_count: i64,
    /// The inflows, zero or positive: income or refunds, which only a category tells apart.
    pub received: i64,
    pub received_count: i64,
}

/// The rows the pseudo category adds up, as `FROM` and `WHERE` over a part `l`: the client's
/// uncategorized page without starting balances. A row whose category was deleted reads as
/// having none, as on that page.
pub(crate) fn uncategorized_rows() -> String {
    format!(
        "FROM v_transactions l LEFT JOIN payees lp ON lp.id = l.payee \
         LEFT JOIN accounts la ON la.id = l.account \
         LEFT JOIN accounts lt ON (lt.id = lp.transfer_acct AND lt.tombstone = 0) \
         WHERE l.is_parent = 0 AND {UNCATEGORIZED} AND IFNULL(l.starting_balance_flag, 0) = 0"
    )
}

fn sums() -> String {
    format!(
        "SELECT l.date / 100, \
         COALESCE(SUM(CASE WHEN l.amount < 0 THEN l.amount ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN l.amount < 0 THEN 1 ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN l.amount > 0 THEN l.amount ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN l.amount > 0 THEN 1 ELSE 0 END), 0) \
         {} AND l.amount <> 0 AND l.date >= ? AND l.date <= ? \
         GROUP BY l.date / 100 ORDER BY 1",
        uncategorized_rows()
    )
}

/// The Uncategorized pseudo category per month, `first` through `last`: rows (parts, not
/// parents) of on-budget accounts with no category, except transfers between on-budget
/// accounts and starting balances. Outflows and inflows are kept apart, never netted.
pub async fn uncategorized_month_sums<C: ConnectionTrait>(
    db: &C,
    first: Month,
    last: Month,
) -> Result<Vec<UncategorizedMonth>, QueryError> {
    if first > last {
        return Err(QueryError::Invalid("first month is after last month"));
    }
    let from = i64::from(first.to_yyyymm()) * 100 + 1;
    let to = i64::from(last.to_yyyymm()) * 100 + 31;
    let rows = db
        .query_all_raw(statement(sums(), vec![from.into(), to.into()]))
        .await?;
    let mut months = Vec::with_capacity(rows.len());
    for row in rows {
        // A date no client writes (a thirteenth month) is in no month's sum, as in the client.
        let Ok(month) = Month::from_yyyymm(row.try_get_by_index(0)?) else {
            continue;
        };
        months.push(UncategorizedMonth {
            month,
            spent: row.try_get_by_index(1)?,
            spent_count: row.try_get_by_index(2)?,
            received: row.try_get_by_index(3)?,
            received_count: row.try_get_by_index(4)?,
        });
    }
    Ok(months)
}
