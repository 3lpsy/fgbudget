use chrono::{DateTime, Utc};
use fgbudget_orm::activity_entry::{self, Column, Entity};
use sea_orm::{
    ActiveModelTrait, ActiveValue::NotSet, ActiveValue::Set, ColumnTrait, ConnectionTrait,
    EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::{ensure, ensure_page_limit, is_id, is_label, is_token};

const MAX_ACTOR_CHARS: usize = 16;
const MAX_ACTION_CHARS: usize = 64;
const MAX_SUBJECT_CHARS: usize = 128;
/// The most bytes of detail one entry keeps.
pub const MAX_ACTIVITY_DETAIL_BYTES: usize = 4096;

/// One thing done to a budget, to record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewActivity {
    pub file_id: String,
    pub actor: String,
    pub user_id: Option<String>,
    pub action: String,
    pub subject: String,
    /// A JSON object of ids, kinds and counts.
    pub detail: Option<String>,
}

/// Appends one entry to a file's activity log.
pub async fn record_activity<C: ConnectionTrait>(
    db: &C,
    new: NewActivity,
    now: DateTime<Utc>,
) -> Result<activity_entry::Model, QueryError> {
    ensure(is_id(&new.file_id), "file id is malformed")?;
    ensure(is_token(&new.actor, MAX_ACTOR_CHARS), "actor is malformed")?;
    ensure(
        is_token(&new.action, MAX_ACTION_CHARS),
        "action is malformed",
    )?;
    ensure(
        is_label(&new.subject, MAX_SUBJECT_CHARS),
        "subject must be 1..128 characters without control characters",
    )?;
    if let Some(user_id) = &new.user_id {
        ensure(is_id(user_id), "user id is malformed")?;
    }
    ensure(
        new.detail
            .as_ref()
            .is_none_or(|detail| detail.len() <= MAX_ACTIVITY_DETAIL_BYTES),
        "detail must be at most 4096 bytes",
    )?;
    let row = activity_entry::ActiveModel {
        id: NotSet,
        file_id: Set(new.file_id),
        at: Set(now),
        actor: Set(new.actor),
        user_id: Set(new.user_id),
        action: Set(new.action),
        subject: Set(new.subject),
        detail: Set(new.detail),
    };
    Ok(row.insert(db).await?)
}

/// What narrows a page of activity: one action code, one user. Nothing narrows nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActivityFilter<'a> {
    pub action: Option<&'a str>,
    pub user_id: Option<&'a str>,
}

/// One page of a file's activity, newest first, read one past `limit`.
pub async fn page_activity<C: ConnectionTrait>(
    db: &C,
    file_id: &str,
    filter: ActivityFilter<'_>,
    after: Option<i64>,
    limit: u32,
) -> Result<Vec<activity_entry::Model>, QueryError> {
    ensure(is_id(file_id), "file id is malformed")?;
    ensure_page_limit(limit)?;
    let mut entries = Entity::find().filter(Column::FileId.eq(file_id));
    if let Some(action) = filter.action {
        ensure(is_token(action, MAX_ACTION_CHARS), "action is malformed")?;
        entries = entries.filter(Column::Action.eq(action));
    }
    if let Some(user_id) = filter.user_id {
        ensure(is_id(user_id), "user is malformed")?;
        entries = entries.filter(Column::UserId.eq(user_id));
    }
    if let Some(after) = after {
        entries = entries.filter(Column::Id.lt(after));
    }
    Ok(entries
        .order_by_desc(Column::Id)
        .limit(u64::from(limit) + 1)
        .all(db)
        .await?)
}

/// Retention: deletes the entries made before `older_than`. Returns how many went.
pub async fn prune_activity<C: ConnectionTrait>(
    db: &C,
    older_than: DateTime<Utc>,
) -> Result<u64, QueryError> {
    let pruned = Entity::delete_many()
        .filter(Column::At.lt(older_than))
        .exec(db)
        .await?;
    Ok(pruned.rows_affected)
}
