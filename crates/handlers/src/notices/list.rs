use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{NoticeFilter, list_notices};
use fgbudget_wire::{NoticeData, NoticeQuery};
use fgbudget_wire_meta::{ApiError, Pagination, Paginator, ResponseData};

use super::data::{notice_data, scope_of};

/// One page of the notices the actor may see, most recently seen first.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    query: NoticeQuery,
) -> Result<ResponseData<Vec<NoticeData>>, ApiError> {
    let scope = scope_of(db, actor).await?;
    let pagination = Pagination {
        page: query.page,
        size: query.size,
    };
    let filter = NoticeFilter {
        severity: query.severity.map(|severity| severity.as_str().to_owned()),
        source: query.source,
        is_unread_only: query.unread,
    };
    let (notices, total) = list_notices(db, &scope, &filter, &pagination).await?;
    let data = notices.into_iter().map(notice_data).collect();
    Ok(ResponseData::from_page(
        data,
        Paginator::new(&pagination, total),
    ))
}
