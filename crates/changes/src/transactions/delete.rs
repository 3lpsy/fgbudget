use fgbudget_actual_orm::transaction::{Column, Entity};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use super::new::ensure_parts_add_up;
use super::transfer::remove_transfer;
use crate::base::{ChangeError, flag, live_parts, live_transaction, tombstone, update};

const TABLE: &str = "transactions";

/// Deletes a transaction as upstream's `deleteTransaction` and `onDelete` do. A split goes
/// with every part. A part goes alone while the rest still add up, and the last part turns
/// its parent back into a plain transaction. Every transfer's other half is deleted, or
/// unlinked when it is a part, and the deleted row keeps no link.
pub async fn delete_transaction<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    let row = live_transaction(db, id).await?;
    let mut changes = Vec::new();
    if row.is_child == Some(1) {
        let parent_id = row.parent_id.clone().unwrap_or_default();
        let parent = live_transaction(db, &parent_id).await?;
        let rest: Vec<i64> = live_parts(db, &parent_id)
            .await?
            .iter()
            .filter(|part| part.id != row.id)
            .map(|part| part.amount.unwrap_or_default())
            .collect();
        if rest.is_empty() {
            let plain = vec![("isParent", flag(false)), ("error", Value::Null)];
            changes.push(update(TABLE, &parent_id, plain));
        } else {
            ensure_parts_add_up(parent.amount.unwrap_or_default(), &rest)?;
        }
        changes.push(tombstone(TABLE, &row.id));
        if let Some(other) = &row.transferred_id {
            remove_transfer(db, &row.id, other, &mut changes).await?;
        }
        return Ok(changes);
    }
    // Upstream's idsWithChildren: deleted parts are deleted again, and unlinked.
    let parts = Entity::find()
        .filter(Column::ParentId.eq(row.id.as_str()))
        .filter(Column::IsChild.eq(1))
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    let rows = std::iter::once(row).chain(parts);
    let rows: Vec<_> = rows.collect();
    for row in &rows {
        changes.push(tombstone(TABLE, &row.id));
    }
    for row in &rows {
        if let Some(other) = &row.transferred_id {
            remove_transfer(db, &row.id, other, &mut changes).await?;
        }
    }
    Ok(changes)
}
