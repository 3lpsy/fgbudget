use std::collections::{HashMap, HashSet};

use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_actual_queries::{MAX_PAGE, transactions_by_ids};
use fgbudget_auth::Actor;
use fgbudget_changes::{NewSchedule, create_schedule, link_schedules};
use fgbudget_extractors::{BudgetScope, OpenBudget};
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_orm::recurring_item::Status;
use fgbudget_orm::recurring_suggestion::State;
use fgbudget_queries::{
    RecurringItemSet, RecurringRecord, move_recurring_suggestions, open_recurring_suggestions,
};
use fgbudget_recurring::{Amount, Draft, Suggestion};
use fgbudget_wire::{
    RecurringDecideData, RecurringDecideResultData, RecurringDecision, RecurringUndoData,
};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, recurring_error};
use super::summary::waiting;
use super::terms::log;

/// Read categories in bounded batches, independently of the number of suggestions.
async fn usual_categories(
    budget: &mut OpenBudget<'_>,
    found: &[Suggestion],
) -> Result<HashMap<String, String>, ApiError> {
    let ids: Vec<String> = found
        .iter()
        .flat_map(|suggestion| suggestion.series.charges.iter().cloned())
        .collect();
    let live = budget.db().await?;
    let mut rows = Vec::new();
    for chunk in ids.chunks(2 * MAX_PAGE as usize) {
        rows.extend(transactions_by_ids(live, chunk).await.map_err(read_error)?);
    }
    let filed: HashMap<&str, &str> = rows
        .iter()
        .filter_map(|row| Some((row.id.as_str(), row.category.as_deref()?)))
        .collect();
    let mut usual = HashMap::new();
    for suggestion in found {
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let charges = suggestion.series.charges.iter();
        for category in charges.filter_map(|id| filed.get(id.as_str())) {
            *counts.entry(category).or_default() += 1;
        }
        if let Some((category, _)) = counts.into_iter().max_by_key(|(id, count)| (*count, *id)) {
            usual.insert(suggestion.id.clone(), category.to_owned());
        }
    }
    Ok(usual)
}

/// What a series is expected to cost: its range for a bill that varies, else its usual amount.
pub(crate) fn amount_of(suggestion: &Suggestion) -> Amount {
    let series = &suggestion.series;
    if series.variable {
        let (low, high) = (series.lowest, series.highest);
        Amount::Between(low.min(high), low.max(high))
    } else {
        Amount::About(series.typical)
    }
}

/// The schedule a suggestion confirms, due on its next date; a February next date cannot set
/// a month-end series on the 28th.
pub(super) fn plan_of(suggestion: &Suggestion) -> NewSchedule {
    let series = &suggestion.series;
    let amount = amount_of(suggestion);
    let draft = Draft {
        name: None,
        payee: Some(series.payee.clone()),
        account: Some(series.account.clone()),
        amount,
        cadence: series.cadence,
        start: series.recurrence_start(),
    };
    draft.plan(series.next_due)
}

/// Makes one item of each series in one emit: the schedules, their rules and the links to
/// what they rest on, with the rows kept beside them and the suggestions confirmed in the
/// same server commit, so a cut-off request never leaves them open to confirm twice.
/// Answers the new items' ids.
async fn confirm(
    budget: &mut OpenBudget<'_>,
    found: &[Suggestion],
) -> Result<Vec<String>, ApiError> {
    let mut usual = usual_categories(budget, found).await?;
    let now = budget.now();
    let live = budget.db().await?;
    let (mut changes, mut links, mut kept) = (Vec::new(), Vec::new(), Vec::new());
    for suggestion in found {
        let new = plan_of(suggestion);
        // Unnamed, so nothing is read: a name is the only thing checked against the budget.
        changes.extend(
            create_schedule(live, &new, now)
                .await
                .map_err(change_error)?,
        );
        let charges = suggestion.series.charges.iter();
        links.extend(charges.map(|charge| (charge.clone(), new.id.clone())));
        let set = RecurringItemSet {
            status: Status::Active,
            origin: "detected".to_owned(),
            category_id: usual.remove(&suggestion.id),
            is_set_aside: false,
            any_date: false,
        };
        kept.push((new.id, set));
    }
    changes.extend(link_schedules(live, &links).await.map_err(change_error)?);
    let ids = kept.iter().map(|(id, _)| id.clone()).collect();
    let confirmed = found
        .iter()
        .map(|suggestion| suggestion.id.clone())
        .collect();
    let record = RecurringRecord::Confirmed(kept, confirmed);
    budget.emit_recurring(&changes, record).await?;
    Ok(ids)
}

/// One decision for several suggestions: confirm each into an item, or dismiss them for
/// good. What was already decided is skipped and named.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: RecurringDecideData,
) -> Result<ResponseData<RecurringDecideResultData>, ApiError> {
    ensure_enabled(state)?;
    if data.ids.len() > state.bulk_max_items as usize {
        return Err(ApiError::invalid("Too many suggestions at once"));
    }
    // An id named twice is decided, or skipped, once.
    let mut seen = HashSet::new();
    let ids: Vec<String> = data
        .ids
        .into_iter()
        .filter(|id| seen.insert(id.clone()))
        .collect();
    let file_id = scope.file().id.clone();
    let is_confirm = data.action == RecurringDecision::Confirm;
    // Both decisions hold the lease through the state update, so dismissal cannot race an emit.
    let mut budget = scope.open().await?;
    let rows = open_recurring_suggestions(&state.db, &file_id, &ids).await?;
    let open: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
    let skipped = ids.iter().filter(|id| !open.contains(id)).cloned();
    let mut answer = RecurringDecideResultData {
        skipped: skipped.collect(),
        ..RecurringDecideResultData::default()
    };
    let mut item_ids = Vec::new();
    let (moved, code) = if is_confirm {
        if !rows.is_empty() {
            let found: Result<Vec<Suggestion>, _> = rows.iter().map(Suggestion::read).collect();
            item_ids = confirm(&mut budget, &found.map_err(recurring_error)?).await?;
        }
        // Read open under this lease, so every one of them moved with the emit.
        (
            u64::try_from(open.len()).unwrap_or(u64::MAX),
            codes::RECURRING_CONFIRMED,
        )
    } else {
        let to = (State::Open, State::Dismissed);
        let moved = move_recurring_suggestions(&state.db, &file_id, &open, to, Utc::now());
        (moved.await?, codes::RECURRING_DISMISSED)
    };
    answer.done = u32::try_from(moved).unwrap_or(u32::MAX);
    drop(budget);
    if !open.is_empty() {
        log(state, actor, &file_id, (code, "suggestions", open.len())).await;
        answer.undo = Some(RecurringUndoData {
            suggestion_ids: open,
            item_ids,
            action: Some(data.action),
        });
    }
    answer.suggestions = waiting(state, &file_id).await?;
    Ok(ResponseData::from_data(answer))
}
