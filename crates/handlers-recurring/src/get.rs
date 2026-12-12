use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::{RecurringItemDetailData, RecurringPriceChangeData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{day_text, ensure_enabled, item_data, items};

pub(crate) fn missing() -> ApiError {
    ApiError::not_found("Recurring item not found")
}

/// One item with its price changes.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<RecurringItemDetailData>, ApiError> {
    ensure_enabled(state)?;
    let mut budget = scope.read().await?;
    let (found, lookup, _) = items(state, &mut budget).await?;
    let item = found
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(missing)?;
    let changes = item
        .price_changes
        .iter()
        .map(|change| RecurringPriceChangeData {
            date: day_text(change.date),
            from: change.from,
            to: change.to,
        });
    Ok(ResponseData::from_data(RecurringItemDetailData {
        item: item_data(item, &lookup),
        price_changes: changes.collect(),
    }))
}
