use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_changes::{delete_schedules, unlink_schedules};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::change_error;
use fgbudget_queries::RecurringRecord;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, items};
use super::get::missing;
use super::terms::log;

/// Deletes an item: its schedule and rule, as an Actual client deletes them, and what the
/// server kept beside it. Its transactions stay, unlinked, so none names a deleted schedule.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_enabled(state)?;
    let mut budget = scope.open().await?;
    let file_id = budget.file().id.clone();
    // Only a listed item: a schedule with a single date is not this API's to delete.
    let (found, _, _) = items(state, &mut budget).await?;
    if !found.iter().any(|item| item.id == id) {
        return Err(missing());
    }
    let ids = [id.to_owned()];
    let live = budget.db().await?;
    let mut changes = unlink_schedules(live, &ids).await.map_err(change_error)?;
    changes.extend(delete_schedules(live, &ids).await.map_err(change_error)?);
    budget
        .emit_recurring(&changes, RecurringRecord::Remove(id.to_owned()))
        .await?;
    log(state, actor, &file_id, (codes::RECURRING_DELETED, id, 1)).await;
    Ok(ResponseData::from_data(()))
}
