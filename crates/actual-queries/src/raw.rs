use fgbudget_actual_orm::{preference, rule, schedule};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};

use crate::QueryError;
use crate::transactions::{MAX_PAGE, ensure_id};

/// Live rule rows as stored: `conditions` and `actions` are JSON text for the rules crate.
pub async fn rules<C: ConnectionTrait>(db: &C) -> Result<Vec<rule::Model>, QueryError> {
    use rule::{Column, Entity};
    Ok(Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

/// One page of live rule rows by id, read one past `limit` so the caller knows whether more
/// follow. `after` is the id of the last rule of the page before.
pub async fn rule_page<C: ConnectionTrait>(
    db: &C,
    after: Option<&str>,
    limit: u32,
) -> Result<Vec<rule::Model>, QueryError> {
    use rule::{Column, Entity};
    if limit == 0 || limit > MAX_PAGE {
        return Err(QueryError::Invalid("limit must be 1 to 5000"));
    }
    let mut live = Entity::find().filter(Column::Tombstone.eq(0));
    if let Some(after) = after {
        ensure_id(after)?;
        live = live.filter(Column::Id.gt(after));
    }
    Ok(live
        .order_by_asc(Column::Id)
        .limit(u64::from(limit) + 1)
        .all(db)
        .await?)
}

/// Live schedule rows as stored. What a schedule does is in the rule it names.
pub async fn schedules<C: ConnectionTrait>(db: &C) -> Result<Vec<schedule::Model>, QueryError> {
    use schedule::{Column, Entity};
    Ok(Entity::find()
        .filter(Column::Tombstone.eq(0))
        .order_by_desc(Column::SortOrder)
        .order_by_asc(Column::Id)
        .all(db)
        .await?)
}

/// The budget's synced preferences of these ids that hold a value, as `(id, value)`.
pub async fn preferences<C: ConnectionTrait>(
    db: &C,
    ids: &[&str],
) -> Result<Vec<(String, String)>, QueryError> {
    use preference::{Column, Entity};
    let rows = Entity::find()
        .filter(Column::Id.is_in(ids.iter().copied()))
        .order_by_asc(Column::Id)
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| Some((row.id, row.value?)))
        .collect())
}
