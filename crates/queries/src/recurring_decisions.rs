use fgbudget_orm::recurring_suggestion::{Column, Entity, State};
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QuerySelect};

use crate::QueryError;
use crate::validate::{ensure, is_id};

/// Decided fingerprints must be excluded before the next scan fills its suggestion limit.
pub async fn decided_recurring_fingerprints<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<String>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(Entity::find()
        .select_only()
        .column(Column::Fingerprint)
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.ne(State::Open.as_str()))
        .into_tuple()
        .all(db)
        .await?)
}
