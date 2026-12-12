use sea_orm::{ConnectionTrait, Value};

use super::filter::ensure_id;
use crate::budget::uncategorized_rows;
use crate::statement::statement;
use crate::{Date, QueryError};

/// The most payees one answer ranks.
pub const MAX_TOP_PAYEES: u32 = 100;

/// What one payee's rows in a category add up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayeeTotal {
    /// None gathers the rows without a payee, or whose payee is deleted.
    pub payee: Option<String>,
    /// The account's name for a transfer payee; empty without a payee.
    pub name: String,
    /// Plain transactions and parts of splits.
    pub count: i64,
    /// Their signed sum.
    pub amount: i64,
}

const NAME: &str = "COALESCE(a.name, p.name, '')";
const AMOUNT: &str = "COALESCE(SUM(t.amount), 0)";

/// The payees a category's rows went to, from `from` to `to` (both included, each optional):
/// largest sum of either sign first, then by name. A part counts on its own, in its category.
pub async fn category_top_payees<C: ConnectionTrait>(
    db: &C,
    category: &str,
    from: Option<Date>,
    to: Option<Date>,
    limit: u32,
) -> Result<Vec<PayeeTotal>, QueryError> {
    ensure_id(category)?;
    ensure_ranking(from, to, limit)?;
    let mut conditions = vec!["t.is_parent = 0", "t.category = ?"];
    let mut values: Vec<Value> = vec![category.into()];
    if let Some(from) = from {
        conditions.push("t.date >= ?");
        values.push(from.to_yyyymmdd().into());
    }
    if let Some(to) = to {
        conditions.push("t.date <= ?");
        values.push(to.to_yyyymmdd().into());
    }
    values.push(i64::from(limit).into());
    let sql = format!(
        "SELECT t.payee, {NAME}, COUNT(*), {AMOUNT} FROM v_transactions t \
         LEFT JOIN payees p ON p.id = t.payee \
         LEFT JOIN accounts a ON (a.id = p.transfer_acct AND a.tombstone = 0) \
         WHERE {} GROUP BY t.payee \
         ORDER BY ABS({AMOUNT}) DESC, {NAME} COLLATE NOCASE, t.payee LIMIT ?",
        conditions.join(" AND ")
    );
    totals(db, sql, values).await
}

/// The payees the Uncategorized pseudo category's spending went to, ranked as
/// `category_top_payees` ranks a category's: the outflows `uncategorized_month_sums` adds up.
pub async fn uncategorized_top_payees<C: ConnectionTrait>(
    db: &C,
    from: Option<Date>,
    to: Option<Date>,
    limit: u32,
) -> Result<Vec<PayeeTotal>, QueryError> {
    ensure_ranking(from, to, limit)?;
    let mut dates = String::new();
    let mut values: Vec<Value> = Vec::new();
    if let Some(from) = from {
        dates.push_str(" AND l.date >= ?");
        values.push(from.to_yyyymmdd().into());
    }
    if let Some(to) = to {
        dates.push_str(" AND l.date <= ?");
        values.push(to.to_yyyymmdd().into());
    }
    values.push(i64::from(limit).into());
    let (name, amount) = (
        "COALESCE(lt.name, lp.name, '')",
        "COALESCE(SUM(l.amount), 0)",
    );
    let sql = format!(
        "SELECT l.payee, {name}, COUNT(*), {amount} {} AND l.amount < 0{dates} \
         GROUP BY l.payee ORDER BY ABS({amount}) DESC, {name} COLLATE NOCASE, l.payee LIMIT ?",
        uncategorized_rows()
    );
    totals(db, sql, values).await
}

fn ensure_ranking(from: Option<Date>, to: Option<Date>, limit: u32) -> Result<(), QueryError> {
    if limit == 0 || limit > MAX_TOP_PAYEES {
        return Err(QueryError::Invalid("limit must be 1 to 100"));
    }
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        return Err(QueryError::Invalid("from must not be after to"));
    }
    Ok(())
}

async fn totals<C: ConnectionTrait>(
    db: &C,
    sql: String,
    values: Vec<Value>,
) -> Result<Vec<PayeeTotal>, QueryError> {
    let rows = db.query_all_raw(statement(sql, values)).await?;
    let mut totals = Vec::with_capacity(rows.len());
    for row in rows {
        totals.push(PayeeTotal {
            payee: row.try_get_by_index(0)?,
            name: row.try_get_by_index(1)?,
            count: row.try_get_by_index(2)?,
            amount: row.try_get_by_index(3)?,
        });
    }
    Ok(totals)
}
