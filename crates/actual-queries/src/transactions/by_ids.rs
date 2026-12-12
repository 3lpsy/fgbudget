use fgbudget_actual_orm::transaction;
use sea_orm::Value;
use sea_orm::{ConnectionTrait, EntityTrait, QuerySelect};

use super::filter::ensure_id;
use super::row::{COLUMNS, PAYEE_JOIN, attach_parts, read_all};
use super::{MAX_PAGE, Transaction};
use crate::QueryError;

/// The live transactions with these ids, each split with its parts, in two statements however
/// many are asked for. An id that names nothing is absent; the order is not the ids'.
pub async fn transactions_by_ids<C: ConnectionTrait>(
    db: &C,
    ids: &[String],
) -> Result<Vec<Transaction>, QueryError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // A page of duplicates names two transactions per row.
    if ids.len() > 2 * MAX_PAGE as usize {
        return Err(QueryError::Invalid("at most 10000 transactions at a time"));
    }
    ids.iter().try_for_each(|id| ensure_id(id))?;
    let marks = vec!["?"; ids.len()].join(", ");
    let sql =
        format!("SELECT {COLUMNS} FROM v_transactions t {PAYEE_JOIN} WHERE t.id IN ({marks})");
    let values: Vec<Value> = ids.iter().map(|id| id.clone().into()).collect();
    let mut found = read_all(db, &sql, values).await?;
    attach_parts(db, &mut found).await?;
    Ok(found)
}

/// Includes deleted rows and split parts so a retry cannot reuse their ids.
pub async fn is_transaction_id_used<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<bool, QueryError> {
    ensure_id(id)?;
    let existing = transaction::Entity::find_by_id(id)
        .select_only()
        .column(transaction::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
    Ok(existing.is_some())
}
