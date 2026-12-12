use sea_orm::ConnectionTrait;

use crate::QueryError;
use crate::statement::statement;

/// A payee as a client lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payee {
    pub id: String,
    /// The account's name for a transfer payee, whose own name is empty.
    pub name: String,
    /// The account this payee stands for: a transaction with it is a transfer.
    pub transfer_account: Option<String>,
    pub favorite: bool,
    /// Live transactions that resolve to this payee through `payee_mapping`, parts included.
    pub usage: i64,
}

// Upstream's `getPayees` (server/db/index.ts) with a usage count joined on. A transfer payee
// whose account is deleted is left out, as there.
const PAYEES: &str = "SELECT p.id, COALESCE(a.name, p.name), p.transfer_acct, p.favorite, \
     COALESCE(u.used, 0) \
     FROM payees p \
     LEFT JOIN accounts a ON (p.transfer_acct = a.id AND a.tombstone = 0) \
     LEFT JOIN (SELECT payee, COUNT(*) AS used FROM v_transactions_internal_alive \
                WHERE payee IS NOT NULL GROUP BY payee) u ON u.payee = p.id \
     WHERE p.tombstone = 0 AND (p.transfer_acct IS NULL OR a.id IS NOT NULL) \
     ORDER BY p.transfer_acct IS NULL DESC, p.name COLLATE NOCASE, a.offbudget, a.sort_order";

// The same list without the count: it reads `payees` and `accounts` only.
const PAYEE_NAMES: &str = "SELECT p.id, COALESCE(a.name, p.name), p.transfer_acct, p.favorite, 0 \
     FROM payees p \
     LEFT JOIN accounts a ON (p.transfer_acct = a.id AND a.tombstone = 0) \
     WHERE p.tombstone = 0 AND (p.transfer_acct IS NULL OR a.id IS NOT NULL) \
     ORDER BY p.transfer_acct IS NULL DESC, p.name COLLATE NOCASE, a.offbudget, a.sort_order";

async fn read<C: ConnectionTrait>(db: &C, sql: &str) -> Result<Vec<Payee>, QueryError> {
    let rows = db.query_all_raw(statement(sql, Vec::new())).await?;
    let mut payees = Vec::with_capacity(rows.len());
    for row in rows {
        payees.push(Payee {
            id: row.try_get_by_index(0)?,
            name: row
                .try_get_by_index::<Option<String>>(1)?
                .unwrap_or_default(),
            transfer_account: row.try_get_by_index(2)?,
            favorite: row.try_get_by_index::<Option<i64>>(3)? == Some(1),
            usage: row.try_get_by_index(4)?,
        });
    }
    Ok(payees)
}

/// Live payees in the client's order: ordinary payees by name without regard to case, then
/// transfer payees, on-budget accounts first.
pub async fn payees<C: ConnectionTrait>(db: &C) -> Result<Vec<Payee>, QueryError> {
    read(db, PAYEES).await
}

/// The same payees in the same order with `usage` left at 0, for a caller that wants names
/// and ids: counting the use of every payee reads every transaction.
pub async fn payee_names<C: ConnectionTrait>(db: &C) -> Result<Vec<Payee>, QueryError> {
    read(db, PAYEE_NAMES).await
}
