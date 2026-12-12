use std::collections::{HashMap, HashSet};

use fgbudget_actual_orm::{message_crdt, transaction};
use sea_orm::{ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QuerySelect};

/// A snapshot can carry transactions with no sync history. Read their old category under
/// the same transaction as the write, before any cells are applied.
pub(super) async fn unlogged_categories<C: ConnectionTrait>(
    db: &C,
    ids: HashSet<&str>,
) -> Result<HashMap<String, Option<String>>, DbErr> {
    let ids: Vec<_> = ids.into_iter().collect();
    let mut found = HashMap::new();
    for chunk in ids.chunks(500) {
        let logged = message_crdt::Entity::find()
            .select_only()
            .column(message_crdt::Column::Row)
            .filter(message_crdt::Column::Dataset.eq("transactions"))
            .filter(message_crdt::Column::Column.eq("category"))
            .filter(message_crdt::Column::Row.is_in(chunk.iter().copied()))
            .distinct()
            .into_tuple::<String>()
            .all(db)
            .await?;
        let known: HashSet<_> = logged.into_iter().collect();
        let missing: Vec<_> = chunk
            .iter()
            .copied()
            .filter(|id| !known.contains(*id))
            .collect();
        if !missing.is_empty() {
            let values = transaction::Entity::find()
                .select_only()
                .column(transaction::Column::Id)
                .column(transaction::Column::Category)
                .filter(transaction::Column::Id.is_in(missing))
                .into_tuple::<(String, Option<String>)>()
                .all(db)
                .await?;
            found.extend(values);
        }
    }
    Ok(found)
}
