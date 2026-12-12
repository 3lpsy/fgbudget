use std::sync::Arc;

use fgbudget_orm::file;
use fgbudget_wire::{BankConnectionData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, connection_data, with_usage};
use crate::paging::{Paging, key_moment, moment_key};

/// One page of the budget's connections by cursor, oldest first and then by id. A budget
/// holds a handful, read in the two statements the whole list takes and one per connection of
/// the page for its requests. Without bank sync there are none.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    pages: &PageLimits,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<BankConnectionData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = match &paging.after {
        Some(cursor) => Some((key_moment(cursor)?, cursor.id.as_str())),
        None => None,
    };
    let Some(bank) = bridge.and_then(|worker| worker.bank()) else {
        return Ok(ResponseData::from_data(CursorPage::empty()));
    };
    let views = bank.connections(&file.id).await.map_err(bank_error)?;
    let later = views
        .into_iter()
        .filter(|view| after.is_none_or(|after| (view.created_at, view.id.as_str()) > after));
    let limit = usize::try_from(paging.size).unwrap_or(usize::MAX);
    let rows: Vec<_> = later.take(limit.saturating_add(1)).collect();
    let rows = with_usage(bank, rows).await?;
    Ok(ResponseData::from_data(CursorPage::cut(
        rows,
        paging.size,
        |(view, _)| Cursor::new(moment_key(view.created_at), &view.id),
        |(view, usage)| connection_data(view, usage),
    )))
}
