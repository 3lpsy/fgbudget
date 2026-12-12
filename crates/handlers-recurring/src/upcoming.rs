use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_recurring::upcoming;
use fgbudget_wire::{RecurringUpcomingData, RecurringUpcomingQuery};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{due_data, items};

const DEFAULT_DAYS: u32 = 30;

/// What falls due in the next days, soonest first: bounded by the window, at most 90 days.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    query: RecurringUpcomingQuery,
) -> Result<ResponseData<RecurringUpcomingData>, ApiError> {
    let days = query.days.unwrap_or(DEFAULT_DAYS);
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(RecurringUpcomingData {
            enabled: false,
            days,
            due: Vec::new(),
        }));
    }
    let mut budget = scope.read().await?;
    let (found, lookup, today) = items(state, &mut budget).await?;
    let due = upcoming(&found, today, days);
    Ok(ResponseData::from_data(RecurringUpcomingData {
        enabled: true,
        days,
        due: due
            .iter()
            .map(|due| due_data(due, &found, &lookup))
            .collect(),
    }))
}
