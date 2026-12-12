use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{NoticeFilter, page_notices};
use fgbudget_wire::{NoticeData, NoticePageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};

use super::data::{notice_data, scope_of};
use crate::paging::{Paging, key_moment, moment_key};

/// One page of the notices the actor may see by cursor, most recently seen first and then
/// the higher id. No count is taken: the page after says whether there is one.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    pages: &PageLimits,
    query: NoticePageQuery,
) -> Result<ResponseData<CursorPage<NoticeData>>, ApiError> {
    let scope = scope_of(db, actor).await?;
    scoped(db, &scope, pages, query).await
}

pub async fn scoped(
    db: &DbConnection,
    scope: &fgbudget_queries::NoticeScope,
    pages: &PageLimits,
    query: NoticePageQuery,
) -> Result<ResponseData<CursorPage<NoticeData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = match &paging.after {
        Some(cursor) => Some((key_moment(cursor)?, cursor.id_number::<i64>()?)),
        None => None,
    };
    let filter = NoticeFilter {
        severity: query.severity.map(|severity| severity.as_str().to_owned()),
        source: query.source,
        is_unread_only: query.unread,
    };
    let notices = page_notices(db, scope, &filter, after, paging.size).await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        notices,
        paging.size,
        |notice| Cursor::new(moment_key(notice.last_seen_at), notice.id.to_string()),
        notice_data,
    )))
}
