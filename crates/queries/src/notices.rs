use chrono::{DateTime, Utc};
use fgbudget_orm::{DbConnection, begin_write, notice};
use fgbudget_wire_meta::Pagination;
use sea_orm::{
    ActiveModelTrait, ActiveValue::Set, ColumnTrait, Condition, ConnectionTrait, EntityTrait,
    IntoActiveModel, PaginatorTrait, QueryFilter, QueryOrder,
};
use validator::Validate;

use crate::QueryError;
use crate::validate::{ensure, is_id, is_label};

pub const NOTICE_SEVERITIES: [&str; 3] = ["info", "warning", "error"];
pub const MAX_NOTICE_MESSAGE_CHARS: usize = 500;
pub const MAX_NOTICE_DETAIL_BYTES: usize = 8 * 1024;
pub(crate) const MAX_SOURCE_BYTES: usize = 32;
pub(crate) const MAX_CODE_BYTES: usize = 64;

/// A notice as it is reported. `detail` is a JSON object already cleared of credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNotice {
    pub severity: String,
    pub source: String,
    pub code: String,
    pub message: String,
    pub file_id: Option<String>,
    pub detail: Option<String>,
}

/// Whose notices a reader sees: every one, or those of the budgets they may open. A notice
/// about no budget is the server's own and is in `All` only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeScope {
    All,
    Files(Vec<String>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NoticeFilter {
    pub severity: Option<String>,
    pub source: Option<String>,
    pub is_unread_only: bool,
}

/// A lowercase name of letters, digits and `-`: a source or a code.
pub(crate) fn is_slug(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What is still in the feed, within the reader's scope. `None`: the scope holds nothing.
pub(crate) fn visible(scope: &NoticeScope) -> Option<Condition> {
    let shown = Condition::all().add(notice::Column::DismissedAt.is_null());
    match scope {
        NoticeScope::All => Some(shown),
        NoticeScope::Files(ids) if ids.is_empty() => None,
        NoticeScope::Files(ids) => Some(shown.add(notice::Column::FileId.is_in(ids.clone()))),
    }
}

/// Records a notice. One with the same source, code and budget that nobody dismissed is
/// updated instead: its count rises, and its time, severity, message and detail are replaced.
pub async fn report_notice(
    db: &DbConnection,
    new: NewNotice,
    now: DateTime<Utc>,
) -> Result<notice::Model, QueryError> {
    ensure(
        NOTICE_SEVERITIES.contains(&new.severity.as_str()),
        "notice severity must be info, warning or error",
    )?;
    ensure(
        is_slug(&new.source, MAX_SOURCE_BYTES),
        "notice source must be 1..32 of a-z, 0-9 and -",
    )?;
    ensure(
        is_slug(&new.code, MAX_CODE_BYTES),
        "notice code must be 1..64 of a-z, 0-9 and -",
    )?;
    ensure(
        is_label(&new.message, MAX_NOTICE_MESSAGE_CHARS),
        "notice message must be 1..500 characters without control characters",
    )?;
    ensure(
        new.file_id.as_deref().is_none_or(is_id),
        "notice file id is malformed",
    )?;
    ensure(
        new.detail
            .as_deref()
            .is_none_or(|detail| detail.len() <= MAX_NOTICE_DETAIL_BYTES),
        "notice detail must be at most 8192 bytes",
    )?;
    let about = match &new.file_id {
        Some(id) => notice::Column::FileId.eq(id.as_str()),
        None => notice::Column::FileId.is_null(),
    };
    let txn = begin_write(db).await?;
    let open = notice::Entity::find()
        .filter(notice::Column::Source.eq(new.source.as_str()))
        .filter(notice::Column::Code.eq(new.code.as_str()))
        .filter(about)
        .filter(notice::Column::DismissedAt.is_null())
        .order_by_desc(notice::Column::Id)
        .one(&txn)
        .await?;
    let stored = match open {
        Some(row) => {
            let count = row.count.saturating_add(1);
            let mut row = row.into_active_model();
            row.count = Set(count);
            row.last_seen_at = Set(now);
            row.severity = Set(new.severity);
            row.message = Set(new.message);
            row.detail = Set(new.detail);
            row.update(&txn).await?
        }
        None => {
            let row = notice::ActiveModel {
                created_at: Set(now),
                last_seen_at: Set(now),
                severity: Set(new.severity),
                source: Set(new.source),
                code: Set(new.code),
                message: Set(new.message),
                file_id: Set(new.file_id),
                detail: Set(new.detail),
                count: Set(1),
                read_at: Set(None),
                dismissed_at: Set(None),
                ..Default::default()
            };
            row.insert(&txn).await?
        }
    };
    txn.commit().await?;
    Ok(stored)
}

/// What a reader's filter leaves of the feed. `None`: the scope holds nothing.
pub(crate) fn shown_notices(
    scope: &NoticeScope,
    filter: &NoticeFilter,
) -> Result<Option<Condition>, QueryError> {
    let Some(mut shown) = visible(scope) else {
        return Ok(None);
    };
    if let Some(severity) = &filter.severity {
        ensure(
            NOTICE_SEVERITIES.contains(&severity.as_str()),
            "severity must be info, warning or error",
        )?;
        shown = shown.add(notice::Column::Severity.eq(severity.as_str()));
    }
    if let Some(source) = &filter.source {
        ensure(
            is_slug(source, MAX_SOURCE_BYTES),
            "source must be 1..32 of a-z, 0-9 and -",
        )?;
        shown = shown.add(notice::Column::Source.eq(source.as_str()));
    }
    if filter.is_unread_only {
        shown = shown.add(notice::Column::ReadAt.is_null());
    }
    Ok(Some(shown))
}

/// One page of the feed, most recently seen first, and how many notices match.
pub async fn list_notices<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
    filter: &NoticeFilter,
    pagination: &Pagination,
) -> Result<(Vec<notice::Model>, u64), QueryError> {
    pagination
        .validate()
        .map_err(|_| QueryError::Invalid("pagination is out of range"))?;
    let Some(shown) = shown_notices(scope, filter)? else {
        return Ok((Vec::new(), 0));
    };
    let pages = notice::Entity::find()
        .filter(shown)
        .order_by_desc(notice::Column::LastSeenAt)
        .order_by_desc(notice::Column::Id)
        .paginate(db, u64::from(pagination.size));
    let total = pages.num_items().await?;
    let notices = pages.fetch_page(u64::from(pagination.page)).await?;
    Ok((notices, total))
}

/// How many notices in the reader's scope nobody has read.
pub async fn count_unread_notices<C: ConnectionTrait>(
    db: &C,
    scope: &NoticeScope,
) -> Result<u64, QueryError> {
    let Some(shown) = visible(scope) else {
        return Ok(0);
    };
    Ok(notice::Entity::find()
        .filter(shown)
        .filter(notice::Column::ReadAt.is_null())
        .count(db)
        .await?)
}

/// The rows about one thing: the source, code and budget `report_notice` coalesces by.
fn about(
    source: &str,
    code: &str,
    file_id: Option<&str>,
) -> Result<sea_orm::Select<notice::Entity>, QueryError> {
    ensure(
        is_slug(source, MAX_SOURCE_BYTES) && is_slug(code, MAX_CODE_BYTES),
        "notice source and code must be short names of a-z, 0-9 and -",
    )?;
    ensure(file_id.is_none_or(is_id), "notice file id is malformed")?;
    let file = match file_id {
        Some(id) => notice::Column::FileId.eq(id),
        None => notice::Column::FileId.is_null(),
    };
    Ok(notice::Entity::find()
        .filter(notice::Column::Source.eq(source))
        .filter(notice::Column::Code.eq(code))
        .filter(file))
}

/// Whether the feed holds an open notice about one thing.
pub async fn is_notice_open<C: ConnectionTrait>(
    db: &C,
    source: &str,
    code: &str,
    file_id: Option<&str>,
) -> Result<bool, QueryError> {
    let open = about(source, code, file_id)?.filter(notice::Column::DismissedAt.is_null());
    Ok(open.count(db).await? > 0)
}

/// Whether any notice about one thing is still stored, a dismissed one included.
pub async fn is_notice_kept<C: ConnectionTrait>(
    db: &C,
    source: &str,
    code: &str,
    file_id: Option<&str>,
) -> Result<bool, QueryError> {
    Ok(about(source, code, file_id)?.count(db).await? > 0)
}
