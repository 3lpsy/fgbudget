use sea_orm::{ConnectionTrait, Value};

use crate::QueryError;
use crate::statement::statement;
use crate::transactions::ensure_id;

const COUNT: &str = "SELECT COUNT(*) FROM transactions WHERE acct = ? AND tombstone = 0";
const BALANCE: &str =
    "SELECT SUM(amount) FROM transactions WHERE acct = ? AND isParent = 0 AND tombstone = 0";
const CLEARED: &str = "SELECT SUM(amount) FROM v_transactions_internal_alive \
     WHERE account = ? AND cleared = 1 AND is_parent = 0";
const UNLOCKED: &str = "SELECT id FROM v_transactions_internal_alive \
     WHERE account = ? AND cleared = 1 AND reconciled = 0 ORDER BY id";
// Upstream's forced close (server/accounts/app.ts): every live row of the account, parts too.
const ROWS: &str = "SELECT id, transfer_id FROM v_transactions WHERE account = ?";
// The live halves, categorized, of the account's transfers with every on-budget account.
const CATEGORIZED_TRANSFERS: &str = "SELECT t.id FROM transactions t \
     JOIN transactions o ON o.id = t.transferred_id \
     JOIN accounts ta ON ta.id = t.acct \
     JOIN accounts oa ON oa.id = o.acct \
     WHERE t.tombstone = 0 AND o.tombstone = 0 AND t.category IS NOT NULL \
     AND ((t.acct = ? AND oa.offbudget = 0) OR (o.acct = ? AND ta.offbudget = 0)) \
     ORDER BY t.id";

/// A row of an account and the other half of its transfer, if it is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRow {
    pub id: String,
    pub transfer_id: Option<String>,
}

/// A sum or count over one bound value, zero when there are no rows.
async fn total<C: ConnectionTrait>(
    db: &C,
    sql: &str,
    values: Vec<Value>,
) -> Result<i64, QueryError> {
    let row = db.query_one_raw(statement(sql, values)).await?;
    Ok(match row {
        Some(row) => row.try_get_by_index::<Option<i64>>(0)?.unwrap_or_default(),
        None => 0,
    })
}

/// The first column of every row of a query over one account.
async fn ids<C: ConnectionTrait>(
    db: &C,
    sql: &str,
    values: Vec<Value>,
) -> Result<Vec<String>, QueryError> {
    let rows = db.query_all_raw(statement(sql, values)).await?;
    Ok(rows
        .into_iter()
        .map(|row| row.try_get_by_index(0))
        .collect::<Result<_, _>>()?)
}

/// How many live rows the account holds, parents and parts alike.
pub async fn live_row_count<C: ConnectionTrait>(db: &C, account: &str) -> Result<i64, QueryError> {
    ensure_id(account)?;
    total(db, COUNT, vec![account.into()]).await
}

/// What the account's live rows add up to, parts rather than their parents: what
/// upstream's `closeAccount` transfers away.
pub async fn closing_balance<C: ConnectionTrait>(db: &C, account: &str) -> Result<i64, QueryError> {
    ensure_id(account)?;
    total(db, BALANCE, vec![account.into()]).await
}

/// What the account's cleared rows add up to, parts rather than their parents.
pub async fn cleared_balance<C: ConnectionTrait>(db: &C, account: &str) -> Result<i64, QueryError> {
    ensure_id(account)?;
    total(db, CLEARED, vec![account.into()]).await
}

/// The ids of the account's cleared, unreconciled rows, parts included, in id order.
pub async fn unreconciled_cleared<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<Vec<String>, QueryError> {
    ensure_id(account)?;
    ids(db, UNLOCKED, vec![account.into()]).await
}

/// Every live row of the account, parts included, with its transfer's other half.
pub async fn account_rows<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<Vec<AccountRow>, QueryError> {
    ensure_id(account)?;
    let mut found = Vec::new();
    for row in db
        .query_all_raw(statement(ROWS, vec![account.into()]))
        .await?
    {
        found.push(AccountRow {
            id: row.try_get_by_index(0)?,
            transfer_id: row.try_get_by_index(1)?,
        });
    }
    Ok(found)
}

/// The categorized live halves of the account's transfers with on-budget accounts, in id
/// order: what upstream's `clearCategory` clears when the account comes on budget.
pub async fn categorized_transfers<C: ConnectionTrait>(
    db: &C,
    account: &str,
) -> Result<Vec<String>, QueryError> {
    ensure_id(account)?;
    ids(
        db,
        CATEGORIZED_TRANSFERS,
        vec![account.into(), account.into()],
    )
    .await
}
