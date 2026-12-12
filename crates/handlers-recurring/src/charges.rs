use fgbudget_actual_queries::{Date, schedule_charge_page, stored_schedule};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::paging::Paging;
use fgbudget_wire::{RecurringChargeData, ScopedPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::get::missing;

/// One page of the transactions linked to an item, newest first, by cursor. Empty while
/// the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
    query: ScopedPageQuery,
) -> Result<ResponseData<CursorPage<RecurringChargeData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    }
    let after = match &paging.after {
        Some(cursor) => {
            let day = Date::from_yyyymmdd(cursor.key_number::<i64>()?);
            let day = day.map_err(|_| ApiError::invalid("after is not a page's next"))?;
            Some((day, cursor.id.as_str()))
        }
        None => None,
    };
    let mut budget = scope.read().await?;
    let live = budget.db().await?;
    let schedule = stored_schedule(live, id).await.map_err(read_error)?;
    schedule.ok_or_else(missing)?;
    let found = schedule_charge_page(live, id, after, paging.size).await;
    let mut found = found.map_err(read_error)?;
    let has_more = found.len() > paging.size as usize;
    found.truncate(paging.size as usize);
    let next = found
        .last()
        .filter(|_| has_more)
        .map(|last| Cursor::new(last.date.to_yyyymmdd().to_string(), last.id.clone()).encode());
    let items = found.into_iter().map(|row| RecurringChargeData {
        id: row.id,
        date: row.date.to_string(),
        amount: row.amount,
        category_id: row.category,
    });
    Ok(ResponseData::from_data(CursorPage {
        items: items.collect(),
        next,
    }))
}
