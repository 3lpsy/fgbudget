use fgbudget_actual_queries::series_names;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::paging::Paging;
use fgbudget_queries::page_recurring_suggestions;
use fgbudget_recurring::Suggestion;
use fgbudget_wire::{RecurringSuggestionData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::{recurring_error, suggestion_data};

/// One page of the series waiting for a person, surest first, by cursor. Empty while the
/// feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<RecurringSuggestionData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    let empty = CursorPage {
        items: Vec::new(),
        next: None,
    };
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(empty));
    }
    let after = match &paging.after {
        Some(cursor) => Some((cursor.key_number::<u8>()?, cursor.id.as_str())),
        None => None,
    };
    let file_id = &scope.file().id;
    let mut rows = page_recurring_suggestions(&state.db, file_id, after, paging.size).await?;
    if rows.is_empty() {
        return Ok(ResponseData::from_data(empty));
    }
    let has_more = rows.len() > paging.size as usize;
    rows.truncate(paging.size as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|last| Cursor::new(last.confidence.to_string(), last.id.clone()).encode());
    let found = rows
        .iter()
        .map(Suggestion::read)
        .collect::<Result<Vec<_>, _>>()
        .map_err(recurring_error)?;
    let ids: Vec<_> = found
        .iter()
        .map(|s| (s.series.payee.as_str(), s.series.account.as_str()))
        .collect();
    let mut budget = scope.read().await?;
    let names = series_names(budget.db().await?, &ids)
        .await
        .map_err(read_error)?;
    let items = found
        .into_iter()
        .zip(names)
        .map(|(series, names)| suggestion_data(series, names));
    Ok(ResponseData::from_data(CursorPage {
        items: items.collect(),
        next,
    }))
}
