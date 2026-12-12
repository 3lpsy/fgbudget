use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, registry_error};
use fgbudget_recurring_upkeep::UpkeepError;
use fgbudget_wire::RecurringScanData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, recurring_error};
use super::summary::waiting;

fn upkeep_error(error: UpkeepError) -> ApiError {
    match error {
        UpkeepError::Recurring(error) => recurring_error(error),
        UpkeepError::Change(error) => change_error(error),
        UpkeepError::Registry(error) => registry_error(&error),
        UpkeepError::Server(error) => error.into(),
        UpkeepError::Day => ApiError::panic("Internal server error"),
    }
}

/// One recurring pass now, as the worker takes it: suggestions are stored and next dates
/// that were paid move on.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<RecurringScanData>, ApiError> {
    ensure_enabled(state)?;
    let mut budget = scope.open().await?;
    let now = budget.now();
    let (lease, file) = budget.lease()?;
    let file = file.clone();
    let kept = state
        .recurring
        .keep(&state.db, lease, &file, (now, Utc::now()))
        .await;
    let kept = kept.map_err(upkeep_error)?;
    tracing::info!(
        budget_id = %file.id,
        found = kept.scan.found,
        suggested = kept.scan.new,
        advanced = kept.advanced,
        "recurring scan finished"
    );
    Ok(ResponseData::from_data(RecurringScanData {
        found: u32::try_from(kept.scan.found).unwrap_or(u32::MAX),
        new: u32::try_from(kept.scan.new).unwrap_or(u32::MAX),
        suggestions: waiting(state, &file.id).await?,
    }))
}
