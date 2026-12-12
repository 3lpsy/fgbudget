use chrono::{DateTime, Utc};
use fgbudget_orm::inbox_item::{self, Column, Entity, Kind, STATE_OPEN};
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait,
    QueryFilter, QueryOrder, QuerySelect,
};

use crate::validate::{ensure, is_id, is_label};
use crate::{QueryError, new_uuid};

/// The most open items one listing returns. A household's inbox holds a few dozen.
pub const MAX_INBOX_ITEMS: u64 = 500;
const MAX_PAYLOAD_BYTES: usize = 256 * 1024;
const MAX_REF_CHARS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewInboxItem {
    pub file_id: String,
    pub kind: Kind,
    pub transaction_id: String,
    /// The second transaction or the message; empty when the kind has neither.
    pub other_id: String,
    pub payload: String,
}

/// How many items of each kind are open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InboxCounts {
    pub categorize: u64,
    pub receipts: u64,
    pub duplicates: u64,
}

fn ensure_ref(id: &str) -> Result<(), QueryError> {
    ensure(
        is_label(id, MAX_REF_CHARS),
        "a referenced id must be 1..128 characters without control characters",
    )
}

pub(crate) fn ensure_payload(payload: &str) -> Result<(), QueryError> {
    ensure(
        !payload.is_empty() && payload.len() <= MAX_PAYLOAD_BYTES,
        "inbox payload must be 1..262144 bytes",
    )
}

/// Opens an item, or returns `None` when the same finding was opened before, answered or not.
pub async fn open_inbox_item<C: ConnectionTrait>(
    db: &C,
    new: NewInboxItem,
    now: DateTime<Utc>,
) -> Result<Option<inbox_item::Model>, QueryError> {
    ensure(is_id(&new.file_id), "file id is malformed")?;
    ensure_ref(&new.transaction_id)?;
    if !new.other_id.is_empty() {
        ensure_ref(&new.other_id)?;
    }
    ensure_payload(&new.payload)?;
    let row = inbox_item::ActiveModel {
        id: Set(new_uuid()?),
        file_id: Set(new.file_id),
        kind: Set(new.kind.as_str().to_owned()),
        transaction_id: Set(new.transaction_id),
        other_id: Set(new.other_id),
        payload: Set(new.payload),
        state: Set(STATE_OPEN.to_owned()),
        resolution: Set(None),
        created_at: Set(now),
        resolved_at: Set(None),
    };
    match row.insert(db).await.map_err(QueryError::from) {
        Ok(stored) => Ok(Some(stored)),
        Err(QueryError::Exists) => Ok(None),
        Err(error) => Err(error),
    }
}

/// One item of a file, open or answered.
pub async fn find_inbox_item<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    id: &str,
) -> Result<Option<inbox_item::Model>, QueryError> {
    if !is_id(file_id) || !is_id(id) {
        return Ok(None);
    }
    Ok(Entity::find_by_id(id)
        .filter(Column::FileId.eq(file_id))
        .one(db)
        .await?)
}

/// The item for one finding, open or answered.
pub async fn find_inbox_finding<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    kind: Kind,
    transaction_id: &str,
    other_id: &str,
) -> Result<Option<inbox_item::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::Kind.eq(kind.as_str()))
        .filter(Column::TransactionId.eq(transaction_id))
        .filter(Column::OtherId.eq(other_id))
        .one(db)
        .await?)
}

/// A file's open items, newest first, at most `MAX_INBOX_ITEMS`.
pub async fn list_open_inbox_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<Vec<inbox_item::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    Ok(Entity::find()
        .filter(Column::FileId.eq(file_id))
        .filter(Column::State.eq(STATE_OPEN))
        .order_by_desc(Column::CreatedAt)
        .order_by_asc(Column::Id)
        .limit(MAX_INBOX_ITEMS)
        .all(db)
        .await?)
}

pub async fn count_open_inbox_items<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
) -> Result<InboxCounts, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    let mut counts = InboxCounts::default();
    for kind in [Kind::Categorize, Kind::Receipt, Kind::Duplicate] {
        let count = Entity::find()
            .filter(Column::FileId.eq(file_id))
            .filter(Column::State.eq(STATE_OPEN))
            .filter(Column::Kind.eq(kind.as_str()))
            .count(db)
            .await?;
        match kind {
            Kind::Categorize => counts.categorize = count,
            Kind::Receipt => counts.receipts = count,
            Kind::Duplicate => counts.duplicates = count,
        }
    }
    Ok(counts)
}
