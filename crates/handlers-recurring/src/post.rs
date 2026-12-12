use chrono::{Days, NaiveDate, Utc};
use fgbudget_activity_log::codes;
use fgbudget_actual_queries::transaction;
use fgbudget_auth::Actor;
use fgbudget_changes::{create_schedule, link_schedules};
use fgbudget_extractors::{BudgetScope, OpenBudget};
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::{change_error, read_error};
use fgbudget_handlers::lookup::Lookup;
use fgbudget_orm::recurring_item::Status;
use fgbudget_orm::recurring_suggestion::State;
use fgbudget_queries::RecurringRecord;
use fgbudget_queries::{RecurringItemSet, move_recurring_suggestions, open_recurring_suggestions};
use fgbudget_recurring::{Amount, Draft, Suggestion, day_of};
use fgbudget_wire::{RecurringItemDetailData, RecurringItemStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{cadence_of, ensure_enabled, recurring_error, today};
use super::decide::amount_of;
use super::terms::{ItemIds, amount, day, ensure_known, log};

/// What a new item starts from besides the fields given: a transaction or a suggestion.
#[derive(Default)]
struct Source {
    payee: Option<String>,
    account: Option<String>,
    category: Option<String>,
    amount: Option<Amount>,
    /// The day of the last charge it rests on, which paid its own date.
    seen: Option<NaiveDate>,
    /// A suggestion's `recurrence_start` and `next_due`.
    start: Option<NaiveDate>,
    next_due: Option<NaiveDate>,
    links: Vec<String>,
    suggestion: Option<String>,
}

async fn source(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    data: &RecurringItemStoreData,
) -> Result<Source, ApiError> {
    if let Some(id) = data.transaction_id.as_deref() {
        let found = transaction(budget.db().await?, id)
            .await
            .map_err(read_error)?;
        let row = found.ok_or_else(|| ApiError::not_found("Transaction not found"))?;
        return Ok(Source {
            payee: row.payee,
            account: row.account,
            category: row.category,
            amount: Some(Amount::About(row.amount)).filter(|amount| amount.typical() != 0),
            seen: day_of(row.date),
            start: None,
            next_due: None,
            links: vec![row.id],
            suggestion: None,
        });
    }
    let Some(id) = data.suggestion_id.as_deref() else {
        return Ok(Source::default());
    };
    let file_id = budget.file().id.clone();
    let rows = open_recurring_suggestions(&state.db, &file_id, &[id.to_owned()]).await?;
    let row = rows.first();
    let row = row.ok_or_else(|| ApiError::not_found("Suggestion not found or already decided"))?;
    let found = Suggestion::read(row).map_err(recurring_error)?;
    let expected = amount_of(&found);
    let start = found.series.recurrence_start();
    let series = found.series;
    Ok(Source {
        payee: Some(series.payee),
        account: Some(series.account),
        category: None,
        amount: Some(expected),
        seen: Some(series.last),
        start: Some(start),
        next_due: Some(series.next_due),
        links: series.charges,
        suggestion: Some(found.id),
    })
}

fn given(id: Option<&String>) -> Option<String> {
    id.filter(|id| !id.is_empty()).cloned()
}

/// Adds a recurring item: a schedule and its rule, as an Actual client would write them, in
/// one emit with the links to what it rests on. Fields given beside a source win.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: RecurringItemStoreData,
) -> Result<ResponseData<RecurringItemDetailData>, ApiError> {
    ensure_enabled(state)?;
    let mut budget = scope.open().await?;
    let today = today(&budget)?;
    let now = budget.now();
    let file_id = budget.file().id.clone();
    let from = source(state, &mut budget, &data).await?;
    let payee = given(data.payee_id.as_ref()).or(from.payee);
    let account = given(data.account_id.as_ref()).or(from.account);
    let category = given(data.category_id.as_ref()).or(from.category);
    let Some(payee) = payee else {
        return Err(ApiError::invalid("A recurring item needs a payee"));
    };
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let ids = ItemIds {
        payee: Some(&payee),
        account: account.as_deref(),
        category: category.as_deref(),
    };
    ensure_known(&lookup, &ids)?;
    let expected = amount(data.amount, (data.amount_low, data.amount_high))?.or(from.amount);
    let expected = expected.ok_or_else(|| ApiError::invalid("A recurring item needs an amount"))?;
    let cadence = data.cadence.and_then(cadence_of);
    let cadence = cadence.ok_or_else(|| ApiError::invalid("Choose how often it recurs"))?;
    let start = match data.start.as_deref() {
        Some(text) => day(text)?,
        None => from.start.or(from.seen).unwrap_or(today),
    };
    // A suggestion's next date stands unless a start is given; a charge seen pays its own date.
    let due_from = match (data.start.as_deref(), from.next_due) {
        (None, Some(next_due)) => next_due,
        _ => from.seen.map_or(start, |seen| {
            seen.checked_add_days(Days::new(1)).unwrap_or(seen)
        }),
    };
    let name = data.name.as_deref().map(str::trim);
    let draft = Draft {
        name: name.filter(|name| !name.is_empty()).map(str::to_owned),
        payee: Some(payee),
        account,
        amount: expected,
        cadence,
        start,
    };
    let new = draft.plan(due_from);
    let mut changes = create_schedule(live, &new, now)
        .await
        .map_err(change_error)?;
    let links: Vec<(String, String)> = from
        .links
        .iter()
        .map(|charge| (charge.clone(), new.id.clone()))
        .collect();
    changes.extend(link_schedules(live, &links).await.map_err(change_error)?);
    let origin = if from.suggestion.is_some() {
        "detected"
    } else {
        "manual"
    };
    let set = RecurringItemSet {
        status: Status::Active,
        origin: origin.to_owned(),
        category_id: category,
        is_set_aside: data.set_aside.unwrap_or(false),
        any_date: data.any_date.unwrap_or(false),
    };
    budget
        .emit_recurring(&changes, RecurringRecord::Set(new.id.clone(), set))
        .await?;
    if let Some(id) = from.suggestion {
        let ids = [id];
        let moved = (State::Open, State::Confirmed);
        move_recurring_suggestions(&state.db, &file_id, &ids, moved, Utc::now()).await?;
    }
    log(state, actor, &file_id, (codes::RECURRING_ADDED, &new.id, 1)).await;
    drop(budget);
    super::get::handle(state, scope, &new.id).await
}
