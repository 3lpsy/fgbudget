use sea_orm::ConnectionTrait;

use super::filter::UNCATEGORIZED;
use crate::QueryError;
use crate::statement::statement;

/// How many transactions the client's "uncategorized" page lists: live, in an on-budget
/// account, no category, and not a transfer to another on-budget account. A split counts
/// each matching part.
pub async fn uncategorized_count<C: ConnectionTrait>(db: &C) -> Result<i64, QueryError> {
    let sql = format!(
        "SELECT COUNT(*) FROM v_transactions l LEFT JOIN payees lp ON lp.id = l.payee \
         LEFT JOIN accounts la ON la.id = l.account \
         LEFT JOIN accounts lt ON (lt.id = lp.transfer_acct AND lt.tombstone = 0) \
         WHERE l.is_parent = 0 AND {UNCATEGORIZED}"
    );
    let row = db.query_one_raw(statement(sql, Vec::new())).await?;
    Ok(match row {
        Some(row) => row.try_get_by_index(0)?,
        None => 0,
    })
}
