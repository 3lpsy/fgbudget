use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::paging::Paging;
use fgbudget_recurring::{Item, ItemStatus};
use fgbudget_wire::{RecurringItemData, RecurringPageQuery, RecurringStatus};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, ResponseData};

use super::data::{day_text, item_data, items, payee_name, shown_name};

fn wanted(status: RecurringStatus) -> ItemStatus {
    match status {
        RecurringStatus::Active => ItemStatus::Active,
        RecurringStatus::Paused => ItemStatus::Paused,
        RecurringStatus::Cancelled => ItemStatus::Cancelled,
        RecurringStatus::Ended => ItemStatus::Ended,
    }
}

/// Where an item sorts: what still costs money first, then by its next date, soonest first.
fn key(item: &Item) -> String {
    let rank = match item.status {
        ItemStatus::Active => 0,
        ItemStatus::Paused => 1,
        ItemStatus::Cancelled | ItemStatus::Ended => 2,
    };
    // An item with no date left sorts after every dated one of its rank.
    let due = item
        .next_due
        .map_or_else(|| "9999-12-31".to_owned(), day_text);
    format!("{rank}{due}")
}

/// One page of a budget's recurring items by cursor. Empty while the feature is off. The
/// schedules of a budget are few and are read whole; the cursor keeps the answer bounded.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: RecurringPageQuery,
) -> Result<ResponseData<CursorPage<RecurringItemData>>, ApiError> {
    let paging = Paging::of(&state.pages, query.size, query.after.as_deref())?;
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(CursorPage {
            items: Vec::new(),
            next: None,
        }));
    }
    let mut budget = scope.read().await?;
    let (found, lookup, _) = items(state, &mut budget).await?;
    let status = query.status.map(wanted);
    let search = query.wanted().map(str::to_lowercase);
    let is_found = |item: &Item| {
        search.as_deref().is_none_or(|text| {
            let payee = payee_name(&lookup, item.payee.as_deref());
            let name = shown_name(item, &lookup).to_lowercase();
            name.contains(text) || payee.is_some_and(|payee| payee.to_lowercase().contains(text))
        })
    };
    let mut listed: Vec<(String, &Item)> = found
        .iter()
        .filter(|item| status.is_none_or(|status| item.status == status))
        .filter(|item| is_found(item))
        .map(|item| (key(item), item))
        .collect();
    listed.sort_by(|a, b| (&a.0, &a.1.id).cmp(&(&b.0, &b.1.id)));
    if let Some(after) = &paging.after {
        listed.retain(|(key, item)| {
            (key.as_str(), item.id.as_str()) > (after.key.as_str(), after.id.as_str())
        });
    }
    let size = paging.size as usize;
    let next = (listed.len() > size)
        .then(|| listed.get(size.saturating_sub(1)))
        .flatten()
        .map(|(key, item)| Cursor::new(key.clone(), item.id.clone()).encode());
    let items = listed.iter().take(size);
    Ok(ResponseData::from_data(CursorPage {
        items: items.map(|(_, item)| item_data(item, &lookup)).collect(),
        next,
    }))
}
