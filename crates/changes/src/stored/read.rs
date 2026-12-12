use fgbudget_actual_orm::transaction::{Column, Entity};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::StoredTransaction;
use crate::base::{ChangeError, ensure_id};

/// The row with this id, deleted or not; none when the budget never held it.
pub async fn stored_transaction<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Option<StoredTransaction>, ChangeError> {
    ensure_id(id)?;
    let row = Entity::find_by_id(id).one(db).await?;
    Ok(row.as_ref().map(StoredTransaction::of))
}

/// Every part a split ever had, deleted ones included, highest `sort_order` first.
pub async fn stored_parts<C: ConnectionTrait>(
    db: &C,
    parent: &str,
) -> Result<Vec<StoredTransaction>, ChangeError> {
    ensure_id(parent)?;
    let rows = Entity::find()
        .filter(Column::ParentId.eq(parent))
        .filter(Column::IsChild.eq(1))
        .all(db)
        .await?;
    let mut parts: Vec<StoredTransaction> = rows.iter().map(StoredTransaction::of).collect();
    parts.sort_by(|a, b| {
        let order = |t: &StoredTransaction| t.sort_order.unwrap_or_default();
        order(b).total_cmp(&order(a)).then_with(|| a.id.cmp(&b.id))
    });
    Ok(parts)
}

/// The live whole transactions of one account dated `from` to `to`, both `YYYYMMDD` and
/// included: no parts, no deleted rows.
pub async fn stored_between<C: ConnectionTrait>(
    db: &C,
    account: &str,
    from: i64,
    to: i64,
) -> Result<Vec<StoredTransaction>, ChangeError> {
    ensure_id(account)?;
    let rows = Entity::find()
        .filter(Column::Acct.eq(account))
        .filter(Column::Tombstone.eq(0))
        .filter(Column::IsChild.eq(0))
        .filter(Column::Date.between(from, to))
        .all(db)
        .await?;
    Ok(rows.iter().map(StoredTransaction::of).collect())
}

/// The live whole transactions of every account dated `from` to `to`, both `YYYYMMDD` and
/// included: where the other half of a transfer a bank reported twice is looked for.
pub async fn stored_on_days<C: ConnectionTrait>(
    db: &C,
    from: i64,
    to: i64,
) -> Result<Vec<StoredTransaction>, ChangeError> {
    let rows = Entity::find()
        .filter(Column::Tombstone.eq(0))
        .filter(Column::IsChild.eq(0))
        .filter(Column::Date.between(from, to))
        .all(db)
        .await?;
    Ok(rows.iter().map(StoredTransaction::of).collect())
}
