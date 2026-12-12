use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_queries::count_recurring_suggestions;
use fgbudget_recurring::Summary;
use fgbudget_wire::RecurringSummaryData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::items;

/// How many suggestions wait in a budget.
pub(crate) async fn waiting(state: &AppState, file_id: &str) -> Result<u32, ApiError> {
    let count = count_recurring_suggestions(&state.db, file_id).await?;
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The totals of a budget's recurring items; all zero while the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<RecurringSummaryData>, ApiError> {
    if !state.recurring.settings.enabled {
        return Ok(ResponseData::from_data(RecurringSummaryData::default()));
    }
    let mut budget = scope.read().await?;
    let (found, lookup, today) = items(state, &mut budget).await?;
    let net = super::breakdown::breakdown(&found, &lookup)
        .net
        .ok_or_else(|| ApiError::invalid("Recurring totals exceed the supported amount"))?;
    let summary = Summary::of(&found, today);
    Ok(ResponseData::from_data(RecurringSummaryData {
        enabled: true,
        monthly: net.monthly,
        annual: net.yearly,
        active: summary.active,
        paused: summary.paused,
        cancelled: summary.cancelled,
        ended: summary.ended,
        flagged: summary.flagged,
        due_7_count: summary.due_7_count,
        due_7_amount: summary.due_7_amount,
        due_30_count: summary.due_30_count,
        due_30_amount: summary.due_30_amount,
        suggestions: waiting(state, &scope.file().id).await?,
    }))
}
