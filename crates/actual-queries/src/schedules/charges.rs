use sea_orm::{ConnectionTrait, QueryResult, Value};

use crate::statement::statement;
use crate::transactions::{MAX_PAGE, ensure_id};
use crate::{Date, QueryError};

/// The most rows of history one detection pass reads.
pub const MAX_CHARGE_HISTORY: u32 = 50_000;

/// One transaction as recurring items see it: when, how much, whom, and its schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargeRow {
    pub id: String,
    pub date: Date,
    pub amount: i64,
    pub payee: Option<String>,
    pub account: Option<String>,
    pub category: Option<String>,
    pub schedule: Option<String>,
}

const COLUMNS: &str = "t.id, t.date, t.amount, t.payee, t.account, t.category, t.schedule";

fn read(row: &QueryResult) -> Result<ChargeRow, QueryError> {
    Ok(ChargeRow {
        id: row.try_get_by_index(0)?,
        date: Date::from_stored(row.try_get_by_index(1)?),
        amount: row.try_get_by_index::<Option<i64>>(2)?.unwrap_or_default(),
        payee: row.try_get_by_index(3)?,
        account: row.try_get_by_index(4)?,
        category: row.try_get_by_index(5)?,
        schedule: row.try_get_by_index(6)?,
    })
}

async fn read_all<C: ConnectionTrait>(
    db: &C,
    sql: &str,
    values: Vec<Value>,
) -> Result<Vec<ChargeRow>, QueryError> {
    let rows = db.query_all_raw(statement(sql, values)).await?;
    rows.iter().map(read).collect()
}

/// Payments since a day, oldest first: what detection reads. Transfers, starting balances,
/// parts of splits and rows with no payee are left out. One statement over the date index.
pub async fn charge_history<C: ConnectionTrait>(
    db: &C,
    since: Date,
    limit: u32,
) -> Result<Vec<ChargeRow>, QueryError> {
    if limit == 0 || limit > MAX_CHARGE_HISTORY {
        return Err(QueryError::Invalid("history limit must be 1 to 50000"));
    }
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t LEFT JOIN payees p ON p.id = t.payee \
         WHERE t.date >= ? AND t.amount < 0 AND t.is_child = 0 \
         AND IFNULL(t.starting_balance_flag, 0) = 0 AND t.payee IS NOT NULL \
         AND p.transfer_acct IS NULL ORDER BY t.date DESC, t.id LIMIT ?"
    );
    let values = vec![since.to_yyyymmdd().into(), i64::from(limit).into()];
    let mut rows = read_all(db, &sql, values).await?;
    rows.reverse();
    Ok(rows)
}

/// Every transaction linked to a schedule since a day, by schedule and then oldest first:
/// what the figures and flags of all items are computed from, in one statement.
pub async fn linked_charges<C: ConnectionTrait>(
    db: &C,
    since: Date,
) -> Result<Vec<ChargeRow>, QueryError> {
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t WHERE t.id IN \
         (SELECT id FROM transactions WHERE schedule IS NOT NULL AND date >= ?) \
         AND t.is_child = 0 ORDER BY t.schedule, t.date, t.id LIMIT ?"
    );
    let values = vec![
        since.to_yyyymmdd().into(),
        i64::from(MAX_CHARGE_HISTORY).into(),
    ];
    read_all(db, &sql, values).await
}

/// One page of a schedule's linked transactions, newest first and then by id, read one past
/// `limit`. `after` is the day and id of the last row of the page before.
pub async fn schedule_charge_page<C: ConnectionTrait>(
    db: &C,
    schedule_id: &str,
    after: Option<(Date, &str)>,
    limit: u32,
) -> Result<Vec<ChargeRow>, QueryError> {
    ensure_id(schedule_id)?;
    if limit == 0 || limit > MAX_PAGE {
        return Err(QueryError::Invalid("limit must be 1 to 5000"));
    }
    let mut values: Vec<Value> = vec![schedule_id.into()];
    let mut past = "";
    if let Some((date, id)) = after {
        ensure_id(id)?;
        past = "AND (t.date < ? OR (t.date = ? AND t.id > ?))";
        let day = date.to_yyyymmdd();
        values.extend([day.into(), day.into(), id.into()]);
    }
    values.push((i64::from(limit) + 1).into());
    let sql = format!(
        "SELECT {COLUMNS} FROM v_transactions t WHERE t.id IN \
         (SELECT id FROM transactions WHERE schedule = ?) AND t.is_child = 0 {past} \
         ORDER BY t.date DESC, t.id LIMIT ?"
    );
    read_all(db, &sql, values).await
}
