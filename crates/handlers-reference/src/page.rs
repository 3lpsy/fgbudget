use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::paging::{Paging, key_moment, moment_key};
use fgbudget_reference::{DocumentPage, page_documents};
use fgbudget_wire::{ReferenceDocumentData, ReferencePageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::{document_data, reference_error, service, state_of};

/// One page of a budget's documents, newest first, without their text. Empty while the
/// feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: ReferencePageQuery,
) -> Result<ResponseData<CursorPage<ReferenceDocumentData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    let Some(jobs) = service(state) else {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    };
    let after = match &paging.after {
        Some(cursor) => Some((key_moment(cursor)?, cursor.id.clone())),
        None => None,
    };
    let today = jobs.today(Utc::now());
    let expiring_days = jobs.settings().expiring_days;
    // The store reads one past the page, which says whether another follows.
    let page = DocumentPage {
        state: query.state.map(state_of),
        search: query.wanted().map(str::to_owned),
        after,
        limit: paging.size,
        today,
        expiring_days,
    };
    let mut found = page_documents(&state.db, &scope.file().id, &page)
        .await
        .map_err(reference_error)?;
    let size = paging.size as usize;
    let next = (found.len() > size)
        .then(|| found.get(size.saturating_sub(1)))
        .flatten()
        .map(|last| Cursor::new(moment_key(last.created_at), last.id.clone()).encode());
    found.truncate(size);
    let items = found
        .into_iter()
        .map(|document| document_data(document, today, expiring_days))
        .collect();
    Ok(ResponseData::from_data(CursorPage { items, next }))
}
