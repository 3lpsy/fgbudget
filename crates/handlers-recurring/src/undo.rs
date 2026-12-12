use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_changes::{delete_schedules, unlink_schedules};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::change_error;
use fgbudget_orm::recurring_suggestion::State;
use fgbudget_queries::{
    RecurringRecord, move_recurring_suggestions, recurring_items, recurring_suggestions_in_state,
};
use fgbudget_wire::{RecurringDecideResultData, RecurringDecision, RecurringUndoData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_enabled;
use super::summary::waiting;
use super::terms::log;

/// Takes a decision back: the items a confirmation made are deleted, their transactions
/// unlinked, and the suggestions wait again. Only items made from a suggestion are taken
/// back; any other id, or one already deleted, is passed over.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: RecurringUndoData,
) -> Result<ResponseData<RecurringDecideResultData>, ApiError> {
    ensure_enabled(state)?;
    let most = state.bulk_max_items as usize;
    if data.suggestion_ids.len() > most || data.item_ids.len() > most {
        return Err(ApiError::invalid("Too many suggestions at once"));
    }
    let file_id = scope.file().id.clone();
    let from = match data.action {
        Some(RecurringDecision::Dismiss) => State::Dismissed,
        _ => State::Confirmed,
    };
    let kept = recurring_items(&state.db, &file_id).await?;
    let detected: Vec<String> = data
        .item_ids
        .iter()
        .filter(|id| {
            let row = kept.iter().find(|row| row.schedule_id == **id);
            row.is_some_and(|row| row.origin == "detected")
        })
        .cloned()
        .collect();
    let ids = &data.suggestion_ids;
    let moved = if detected.is_empty() {
        let to = (from, State::Open);
        move_recurring_suggestions(&state.db, &file_id, ids, to, Utc::now()).await?
    } else {
        let mut budget = scope.open().await?;
        let live = budget.db().await?;
        let mut changes = unlink_schedules(live, &detected)
            .await
            .map_err(change_error)?;
        let deleted = delete_schedules(live, &detected).await;
        changes.extend(deleted.map_err(change_error)?);
        // In the emit's commit, so the suggestions never wait again beside their schedules.
        let waiting = recurring_suggestions_in_state(&state.db, &file_id, ids, from.as_str());
        let waiting: Vec<String> = waiting.await?.into_iter().map(|row| row.id).collect();
        let record = RecurringRecord::Undone(detected, waiting.clone(), from);
        budget.emit_recurring(&changes, record).await?;
        u64::try_from(waiting.len()).unwrap_or(u64::MAX)
    };
    let done = u32::try_from(moved).unwrap_or(u32::MAX);
    log(
        state,
        actor,
        &file_id,
        (codes::RECURRING_UNDONE, "suggestions", ids.len()),
    )
    .await;
    Ok(ResponseData::from_data(RecurringDecideResultData {
        done,
        skipped: Vec::new(),
        undo: None,
        suggestions: waiting(state, &file_id).await?,
    }))
}
