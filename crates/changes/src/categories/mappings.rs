use fgbudget_actual_orm::category_mapping::{Column, Entity};
use fgbudget_sync_core::Change;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder};

use crate::base::{ChangeError, insert, text, update};

const TABLE: &str = "category_mapping";

/// Every mapping that leads to `from` now leads to `to`, `from`'s own included, so the
/// transactions of a deleted category show the category it went into. Upstream's
/// `deleteCategory` (server/db/index.ts).
pub(crate) async fn forward_mappings<C: ConnectionTrait>(
    db: &C,
    from: &str,
    to: &str,
) -> Result<Vec<Change>, ChangeError> {
    let leading = Entity::find()
        .filter(Column::TransferId.eq(from))
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    let mut changes: Vec<Change> = leading
        .iter()
        .map(|mapping| update(TABLE, &mapping.id, vec![("transferId", text(to))]))
        .collect();
    let own = vec![("transferId", text(to))];
    changes.push(match Entity::find_by_id(from).one(db).await? {
        Some(_) => update(TABLE, from, own),
        None => insert(TABLE, from, own),
    });
    Ok(changes)
}
