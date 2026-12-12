use sea_orm::ConnectionTrait;

use crate::QueryError;
use crate::statement::statement;

// Upstream's getStartingBalancePayee (server/accounts/payees.ts), both lookups unordered.
const FIND_PAYEE: &str =
    "SELECT id FROM payees WHERE LOWER(name) = 'starting balance' AND tombstone = 0 LIMIT 1";
const FIND_CATEGORY: &str = "SELECT id FROM categories WHERE is_income = 1 AND \
     LOWER(name) = 'starting balances' AND tombstone = 0 LIMIT 1";
const ANY_INCOME: &str = "SELECT id FROM categories WHERE is_income = 1 AND tombstone = 0 LIMIT 1";

/// The first column of the first row of a constant query.
async fn first_id<C: ConnectionTrait>(db: &C, sql: &str) -> Result<Option<String>, QueryError> {
    let row = db.query_one_raw(statement(sql, Vec::new())).await?;
    Ok(match row {
        Some(row) => row.try_get_by_index(0)?,
        None => None,
    })
}

/// The live "Starting Balance" payee, by name in any case.
pub async fn starting_balance_payee<C: ConnectionTrait>(
    db: &C,
) -> Result<Option<String>, QueryError> {
    first_id(db, FIND_PAYEE).await
}

/// The live income category "Starting Balances", else any live income category.
pub async fn starting_balance_category<C: ConnectionTrait>(
    db: &C,
) -> Result<Option<String>, QueryError> {
    match first_id(db, FIND_CATEGORY).await? {
        Some(id) => Ok(Some(id)),
        None => first_id(db, ANY_INCOME).await,
    }
}
