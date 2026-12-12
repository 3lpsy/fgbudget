use crate::AppState;
use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_queries::{NoticeScope, count_unread_notices, dismiss_notice, mark_notice_read};
use fgbudget_wire::{NoticeCountData, NoticeData, NoticePageQuery};
use fgbudget_wire_meta::{ApiError, CursorPage, ResponseData};

fn only(scope: &BudgetScope) -> NoticeScope {
    NoticeScope::Files(vec![scope.file().id.clone()])
}
pub async fn page(
    state: &AppState,
    scope: &BudgetScope,
    query: NoticePageQuery,
) -> Result<ResponseData<CursorPage<NoticeData>>, ApiError> {
    super::page::scoped(&state.db, &only(scope), &state.pages, query).await
}
pub async fn count(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<NoticeCountData>, ApiError> {
    let unread = count_unread_notices(&state.db, &only(scope)).await?;
    Ok(ResponseData::from_data(NoticeCountData { unread }))
}
pub async fn mark(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
    dismiss: bool,
) -> Result<ResponseData<()>, ApiError> {
    let id = id
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| ApiError::invalid("Expected a positive notice ID"))?;
    let found = if dismiss {
        dismiss_notice(&state.db, &only(scope), id, Utc::now()).await?
    } else {
        mark_notice_read(&state.db, &only(scope), id, Utc::now()).await?
    };
    if !found {
        return Err(ApiError::not_found("Notice not found"));
    }
    Ok(ResponseData::from_data(()))
}
