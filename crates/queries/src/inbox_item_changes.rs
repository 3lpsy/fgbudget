use chrono::{DateTime, Utc};
use fgbudget_orm::inbox_item::{
    self, Column, Entity, RESOLUTION_DISMISSED, STATE_OPEN, STATE_RESOLVED,
};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    IntoActiveModel, QueryFilter,
};

use crate::QueryError;
use crate::inbox_items::ensure_payload;
use crate::validate::ensure;

const MAX_RESOLUTION_CHARS: usize = 32;

/// Replaces what an open item shows.
pub async fn set_inbox_payload<C: ConnectionTrait>(
    db: &C,
    item: inbox_item::Model,
    payload: String,
) -> Result<inbox_item::Model, QueryError> {
    ensure_payload(&payload)?;
    let mut row = item.into_active_model();
    row.payload = Set(payload);
    Ok(row.update(db).await?)
}

/// Asks an answered finding again: the item is open once more with what it shows now, as
/// new as if it had just been found. An open item is left as it is.
pub async fn reopen_inbox_item<C: ConnectionTrait>(
    db: &C,
    item: inbox_item::Model,
    payload: String,
    now: DateTime<Utc>,
) -> Result<inbox_item::Model, QueryError> {
    ensure_payload(&payload)?;
    if item.state == STATE_OPEN {
        return Ok(item);
    }
    let mut row = item.into_active_model();
    row.payload = Set(payload);
    row.state = Set(STATE_OPEN.to_owned());
    row.resolution = Set(None);
    row.created_at = Set(now);
    row.resolved_at = Set(None);
    Ok(row.update(db).await?)
}

pub(crate) fn ensure_resolution(resolution: &str) -> Result<(), QueryError> {
    let is_word = (1..=MAX_RESOLUTION_CHARS).contains(&resolution.len())
        && resolution
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_');
    ensure(is_word, "resolution must be a short lower-case word")
}

/// Marks an open item answered and says whether it was open. An answered item stays answered.
pub async fn resolve_inbox_item<C: ConnectionTrait>(
    db: &C,
    item: inbox_item::Model,
    resolution: &str,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure_resolution(resolution)?;
    if item.state != STATE_OPEN {
        return Ok(false);
    }
    let mut row = item.into_active_model();
    row.state = Set(STATE_RESOLVED.to_owned());
    row.resolution = Set(Some(resolution.to_owned()));
    row.resolved_at = Set(Some(now));
    row.update(db).await?;
    Ok(true)
}

/// Retention: deletes the items answered before `older_than`, in every file, and returns how
/// many went. Open items stay however old they are, and so do dismissed ones: deleting one
/// would let its question be asked again.
pub async fn prune_answered_inbox_items<C: ConnectionTrait>(
    db: &C,
    older_than: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let answered = Condition::any()
        .add(Column::Resolution.is_null())
        .add(Column::Resolution.ne(RESOLUTION_DISMISSED));
    let pruned = Entity::delete_many()
        .filter(Column::State.eq(STATE_RESOLVED))
        .filter(answered)
        .filter(Column::ResolvedAt.lt(older_than))
        .exec(db)
        .await?;
    Ok(pruned.rows_affected)
}

pub async fn refresh_inbox_payload<C: ConnectionTrait>(
    db: &C,
    item: &inbox_item::Model,
    payload: String,
) -> Result<bool, QueryError> {
    ensure_payload(&payload)?;
    let row = inbox_item::ActiveModel {
        payload: Set(payload),
        ..Default::default()
    };
    let changed = Entity::update_many()
        .set(row)
        .filter(Column::Id.eq(&item.id))
        .filter(Column::FileId.eq(&item.file_id))
        .filter(Column::State.eq(STATE_OPEN))
        .filter(Column::Payload.eq(&item.payload))
        .exec(db)
        .await?;
    Ok(changed.rows_affected == 1)
}
