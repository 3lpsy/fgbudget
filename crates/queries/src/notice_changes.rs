use chrono::{DateTime, Utc};
use fgbudget_orm::notice;
use sea_orm::{
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
    sea_query::Expr,
};

use crate::QueryError;
use crate::notices::{MAX_CODE_BYTES, MAX_SOURCE_BYTES, NoticeScope, is_slug, visible};
use crate::validate::{ensure, is_id};

/// The most rows one prune removes past the count cap; the next prune takes the rest.
const PRUNE_BATCH: u64 = 1_000;

async fn stamp<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
    id: i64,
    column: notice::Column,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    ensure(id > 0, "notice id must be positive")?;
    let Some(shown) = visible(scope) else {
        return Ok(false);
    };
    let stamped = notice::Entity::update_many()
        .col_expr(column, Expr::value(now))
        .filter(notice::Column::Id.eq(id))
        .filter(shown)
        .exec(db)
        .await?;
    Ok(stamped.rows_affected == 1)
}

/// Marks one notice read and says whether the reader could see it. Out of scope is not found.
pub async fn mark_notice_read<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
    id: i64,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    stamp(db, scope, id, notice::Column::ReadAt, now).await
}

/// Takes one notice out of the feed, for everyone who could see it.
pub async fn dismiss_notice<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
    id: i64,
    now: DateTime<Utc>,
) -> Result<bool, QueryError> {
    stamp(db, scope, id, notice::Column::DismissedAt, now).await
}

/// Retention: deletes the notices last seen before `older_than`, then the oldest past the
/// newest `keep`. Returns how many went.
pub async fn prune_notices<C: ConnectionTrait>(
    db: &C,
    older_than: DateTime<Utc>,
    keep: u64,
) -> Result<u64, QueryError> {
    let aged = notice::Entity::delete_many()
        .filter(notice::Column::LastSeenAt.lt(older_than))
        .exec(db)
        .await?;
    let surplus: Vec<i64> = notice::Entity::find()
        .select_only()
        .column(notice::Column::Id)
        .order_by_desc(notice::Column::LastSeenAt)
        .order_by_desc(notice::Column::Id)
        .offset(keep)
        .limit(PRUNE_BATCH)
        .into_tuple()
        .all(db)
        .await?;
    if surplus.is_empty() {
        return Ok(aged.rows_affected);
    }
    let over = notice::Entity::delete_many()
        .filter(notice::Column::Id.is_in(surplus))
        .exec(db)
        .await?;
    Ok(aged.rows_affected + over.rows_affected)
}

/// Takes the open notices about one thing out of the feed, once what they say is no longer
/// so: the same source, code and budget `report_notice` coalesces by. Returns how many went.
pub async fn dismiss_open_notices<C: ConnectionTrait>(
    db: &C,
    source: &str,
    code: &str,
    file_id: Option<&str>,
    now: DateTime<Utc>,
) -> Result<u64, QueryError> {
    ensure(
        is_slug(source, MAX_SOURCE_BYTES) && is_slug(code, MAX_CODE_BYTES),
        "notice source and code must be short names of a-z, 0-9 and -",
    )?;
    ensure(file_id.is_none_or(is_id), "notice file id is malformed")?;
    let about = match file_id {
        Some(id) => notice::Column::FileId.eq(id),
        None => notice::Column::FileId.is_null(),
    };
    let dismissed = notice::Entity::update_many()
        .col_expr(notice::Column::DismissedAt, Expr::value(now))
        .filter(notice::Column::Source.eq(source))
        .filter(notice::Column::Code.eq(code))
        .filter(about)
        .filter(notice::Column::DismissedAt.is_null())
        .exec(db)
        .await?;
    Ok(dismissed.rows_affected)
}
