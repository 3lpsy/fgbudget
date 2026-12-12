use crate::QueryError;
use fgbudget_actual_orm::message_crdt::{Column, Entity};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};
use std::collections::BTreeMap;

/// The latest sync write to each row, including edits made while it was ignored.
pub async fn transaction_versions<C: ConnectionTrait>(
    db: &C,
    ids: &[&str],
) -> Result<BTreeMap<String, String>, QueryError> {
    let mut found = BTreeMap::new();
    for chunk in ids.chunks(500) {
        let rows = Entity::find()
            .select_only()
            .column(Column::Row)
            .column_as(Column::Timestamp.max(), "version")
            .filter(Column::Dataset.eq("transactions"))
            .filter(Column::Row.is_in(chunk.iter().copied()))
            .group_by(Column::Row)
            .into_tuple::<(String, String)>()
            .all(db)
            .await?;
        found.extend(rows);
    }
    Ok(found)
}

/// A live split part or transfer peer pointing into the group would be left dangling.
pub async fn has_external_transaction_links<C: ConnectionTrait>(
    db: &C,
    ids: &[&str],
) -> Result<bool, QueryError> {
    use fgbudget_actual_orm::transaction::{Column, Entity};
    use sea_orm::Condition;
    let members: std::collections::HashSet<_> = ids.iter().copied().collect();
    for chunk in ids.chunks(400) {
        let links = Condition::any()
            .add(Column::ParentId.is_in(chunk.iter().copied()))
            .add(Column::TransferredId.is_in(chunk.iter().copied()));
        let linked = Entity::find()
            .select_only()
            .column(Column::Id)
            .filter(
                Condition::any()
                    .add(Column::Tombstone.eq(0))
                    .add(Column::Tombstone.is_null()),
            )
            .filter(links)
            .into_tuple::<String>()
            .all(db)
            .await?;
        if linked.iter().any(|id| !members.contains(id.as_str())) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A peer can explicitly restore every member in Actual before the server is asked.
pub async fn are_transactions_live<C: ConnectionTrait>(
    db: &C,
    ids: &[&str],
) -> Result<bool, QueryError> {
    use fgbudget_actual_orm::transaction::{Column, Entity};
    use sea_orm::{Condition, PaginatorTrait};
    for chunk in ids.chunks(400) {
        let count = Entity::find()
            .filter(Column::Id.is_in(chunk.iter().copied()))
            .filter(
                Condition::any()
                    .add(Column::Tombstone.eq(0))
                    .add(Column::Tombstone.is_null()),
            )
            .count(db)
            .await?;
        if count != chunk.len() as u64 {
            return Ok(false);
        }
    }
    Ok(!ids.is_empty())
}
