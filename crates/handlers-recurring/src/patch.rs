use fgbudget_activity_log::codes;
use fgbudget_actual_queries::stored_schedule;
use fgbudget_actual_schedules::{Recurs, Terms, When, next_date, to_repr, unmoved};
use fgbudget_auth::Actor;
use fgbudget_changes::{
    rename_schedule, set_schedule_completed, set_schedule_conditions, set_schedule_next_date,
};
use fgbudget_extractors::{BudgetScope, OpenBudget};
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_queries::RecurringRecord;
use fgbudget_recurring::{Item, ItemStatus, cadence_of as plain_cadence, recurs_for};
use fgbudget_sync_core::Change;
use fgbudget_wire::{RecurringItemDetailData, RecurringItemUpdateData, RecurringStatus};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{cadence_of, ensure_enabled, items};
use super::get::missing;
use super::terms::{ItemIds, amount, day, ensure_known, kept, log};

/// The rule's conditions rewritten for a new amount, cadence or next date, keeping every
/// condition it does not know, and the next date reset when the dates changed.
async fn retime(
    budget: &mut OpenBudget<'_>,
    item: &Item,
    data: &RecurringItemUpdateData,
) -> Result<Vec<Change>, ApiError> {
    let given = amount(data.amount, (data.amount_low, data.amount_high))?;
    let next_due = data.next_due.as_deref().map(day).transpose()?;
    let cadence = data.cadence.and_then(cadence_of);
    if data.any_date != Some(true)
        && data.payee_id.is_none()
        && data.account_id.is_none()
        && given.is_none()
        && next_due.is_none()
        && cadence.is_none()
    {
        return Ok(Vec::new());
    }
    let now = budget.now();
    let live = budget.db().await?;
    let stored = stored_schedule(live, &item.id).await.map_err(read_error)?;
    let stored = stored.ok_or_else(missing)?;
    let mut terms = Terms::read(&stored.conditions).map_err(|_| {
        ApiError::conflict("This item's rule was changed in a way only an Actual client can edit")
    })?;
    if let Some(payee) = &data.payee_id {
        terms.payee = Some(payee.clone());
    }
    if let Some(account) = &data.account_id {
        terms.account = Some(account.clone()).filter(|v| !v.is_empty());
    }
    if let Some(given) = given {
        terms.amount = Some(given);
    }
    if data.any_date.unwrap_or(item.any_date)
        && (stored.conditions_op.as_deref() != Some("and")
            || terms.payee.is_none()
            || terms.amount.is_none())
    {
        return Err(ApiError::invalid(
            "Any date needs a payee and amount matched together",
        ));
    }
    if data.payee_id.is_none()
        && data.account_id.is_none()
        && given.is_none()
        && next_due.is_none()
        && cadence.is_none()
    {
        return Ok(Vec::new());
    }
    let plain = match &terms.when {
        Some(When::Recurs(config)) => Recurs::of(config),
        _ => None,
    };
    // The shown date may be one a weekend rule moved; the recurrence keeps the day it left.
    let shown = item.next_due.map(|day| unmoved(&item.when, day));
    let anchor = next_due.or(shown);
    let mut is_retimed = false;
    if cadence.is_some() || next_due.is_some() {
        // A new cadence or date re-anchors the recurrence, so later dates follow it.
        let known = plain.as_ref().and_then(plain_cadence);
        let (Some(cadence), Some(anchor)) = (cadence.or(known), anchor) else {
            return Err(ApiError::conflict(
                "This item's dates were set in an Actual client; choose how often it recurs",
            ));
        };
        let recurs = recurs_for(cadence, anchor);
        let config = match &terms.when {
            Some(When::Recurs(config)) => recurs.config_over(config),
            _ => recurs.config(),
        };
        terms.when = Some(When::Recurs(config));
        is_retimed = true;
    }
    let changes = set_schedule_conditions(
        live,
        &item.id,
        &terms
            .write_edits(&stored.conditions)
            .map_err(|_| ApiError::conflict("The stored match could not be edited"))?,
    )
    .await;
    let mut changes = changes.map_err(change_error)?;
    if is_retimed {
        let next = anchor.and_then(|anchor| next_date(terms.when.as_ref()?, anchor));
        let moved = set_schedule_next_date(live, &item.id, next.map(to_repr), true, now).await;
        changes.extend(moved.map_err(change_error)?);
    }
    Ok(changes)
}

/// Changes only the fields given. Dates and amounts go to the schedule's rule, where Actual
/// clients read them; the status, category and set-aside mark stay with the server.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: RecurringItemUpdateData,
) -> Result<ResponseData<RecurringItemDetailData>, ApiError> {
    ensure_enabled(state)?;
    let mut budget = scope.open().await?;
    let file_id = budget.file().id.clone();
    let (found, lookup, _) = items(state, &mut budget).await?;
    let mut item = found
        .into_iter()
        .find(|item| item.id == id)
        .ok_or_else(missing)?;
    let category = data.category_id.as_deref().filter(|id| !id.is_empty());
    ensure_known(
        &lookup,
        &ItemIds {
            payee: data.payee_id.as_deref(),
            account: data.account_id.as_deref().filter(|v| !v.is_empty()),
            category,
        },
    )?;
    let mut changes = retime(&mut budget, &item, &data).await?;
    if let Some(name) = data.name.as_deref() {
        let name = Some(name.trim()).filter(|name| !name.is_empty());
        let live = budget.db().await?;
        let renamed = rename_schedule(live, id, name).await;
        changes.extend(renamed.map_err(change_error)?);
    }
    if let Some(status) = data.status {
        let (to, is_completed) = match status {
            RecurringStatus::Active => (ItemStatus::Active, false),
            RecurringStatus::Paused => (ItemStatus::Paused, false),
            RecurringStatus::Cancelled | RecurringStatus::Ended => (ItemStatus::Cancelled, true),
        };
        let was_completed = matches!(item.status, ItemStatus::Cancelled | ItemStatus::Ended);
        if was_completed != is_completed {
            let live = budget.db().await?;
            let completed = set_schedule_completed(live, id, is_completed).await;
            changes.extend(completed.map_err(change_error)?);
        }
        item.status = to;
    }
    if data.category_id.is_some() {
        item.category = category.map(str::to_owned);
    }
    if let Some(is_set_aside) = data.set_aside {
        item.is_set_aside = is_set_aside;
    }
    if let Some(any_date) = data.any_date {
        item.any_date = any_date;
    }
    budget
        .emit_recurring(&changes, RecurringRecord::Set(id.to_owned(), kept(&item)))
        .await?;
    log(state, actor, &file_id, (codes::RECURRING_CHANGED, id, 1)).await;
    drop(budget);
    super::get::handle(state, scope, id).await
}
