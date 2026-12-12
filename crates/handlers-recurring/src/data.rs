use chrono::NaiveDate;
use fgbudget_actual_queries::SeriesNames;
use fgbudget_extractors::ReadBudget;
use fgbudget_recurring::{
    Cadence, Due, Flags, Item, ItemStatus, RecurringError, RecurringSettings, Suggestion, day_of,
    load,
};
use fgbudget_wire::{
    RecurringCadence, RecurringDueData, RecurringFlagsData, RecurringItemData, RecurringStatus,
    RecurringSuggestionData,
};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;

/// Refuses an action while recurring items are off. Reads answer empty instead.
pub(crate) fn ensure_enabled(state: &AppState) -> Result<RecurringSettings, ApiError> {
    if state.recurring.settings.enabled {
        Ok(state.recurring.settings)
    } else {
        Err(ApiError::feature_disabled(
            "Recurring items are off on this server",
        ))
    }
}

pub(crate) fn recurring_error(error: RecurringError) -> ApiError {
    match error {
        RecurringError::Budget(error) => read_error(error),
        RecurringError::Server(error) => error.into(),
        RecurringError::Invalid(rule) => ApiError::invalid(rule),
        RecurringError::Payload => {
            tracing::error!("a stored recurring suggestion could not be read");
            ApiError::panic("Internal server error")
        }
    }
}

/// The server's today in the budget's zone, as a calendar day.
pub(crate) fn today(budget: &ReadBudget<'_>) -> Result<NaiveDate, ApiError> {
    day_of(budget.now().today).ok_or_else(|| ApiError::panic("Internal server error"))
}

/// Every item of the open budget with the names its ids stand for.
pub(crate) async fn items(
    state: &AppState,
    budget: &mut ReadBudget<'_>,
) -> Result<(Vec<Item>, Lookup, NaiveDate), ApiError> {
    let today = today(budget)?;
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let found = load(&state.db, live, &file_id, today, &state.recurring.settings).await;
    let found = found.map_err(recurring_error)?;
    let lookup = Lookup::load(live).await?;
    Ok((found, lookup, today))
}

pub fn cadence_data(cadence: Option<Cadence>) -> RecurringCadence {
    match cadence {
        Some(Cadence::Weekly) => RecurringCadence::Weekly,
        Some(Cadence::EveryTwoWeeks) => RecurringCadence::EveryTwoWeeks,
        Some(Cadence::EveryFourWeeks) => RecurringCadence::EveryFourWeeks,
        Some(Cadence::Monthly) => RecurringCadence::Monthly,
        Some(Cadence::Quarterly) => RecurringCadence::Quarterly,
        Some(Cadence::TwiceAYear) => RecurringCadence::TwiceAYear,
        Some(Cadence::Yearly) => RecurringCadence::Yearly,
        None => RecurringCadence::Other,
    }
}

pub fn cadence_of(cadence: RecurringCadence) -> Option<Cadence> {
    Some(match cadence {
        RecurringCadence::Weekly => Cadence::Weekly,
        RecurringCadence::EveryTwoWeeks => Cadence::EveryTwoWeeks,
        RecurringCadence::EveryFourWeeks => Cadence::EveryFourWeeks,
        RecurringCadence::Monthly => Cadence::Monthly,
        RecurringCadence::Quarterly => Cadence::Quarterly,
        RecurringCadence::TwiceAYear => Cadence::TwiceAYear,
        RecurringCadence::Yearly => Cadence::Yearly,
        RecurringCadence::Other => return None,
    })
}

pub(crate) fn status_data(status: ItemStatus) -> RecurringStatus {
    match status {
        ItemStatus::Active => RecurringStatus::Active,
        ItemStatus::Paused => RecurringStatus::Paused,
        ItemStatus::Cancelled => RecurringStatus::Cancelled,
        ItemStatus::Ended => RecurringStatus::Ended,
    }
}

pub(crate) fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

pub(crate) fn payee_name(lookup: &Lookup, id: Option<&str>) -> Option<String> {
    let payee = lookup.payees.get(id?)?;
    Some(payee.name.clone()).filter(|name| !name.trim().is_empty())
}

/// What an item is called: its own name, else its payee's.
pub(crate) fn shown_name(item: &Item, lookup: &Lookup) -> String {
    let own = item.name.clone();
    let named = own.or_else(|| payee_name(lookup, item.payee.as_deref()));
    named.unwrap_or_else(|| "Recurring payment".to_owned())
}

pub(crate) fn item_data(item: &Item, lookup: &Lookup) -> RecurringItemData {
    let (low, high) = item.range();
    let last = item.last_charge();
    let flags = item.flags;
    RecurringItemData {
        id: item.id.clone(),
        name: shown_name(item, lookup),
        payee: payee_name(lookup, item.payee.as_deref()),
        payee_id: item.payee.clone(),
        account: item
            .account
            .as_deref()
            .and_then(|id| lookup.account_name(id)),
        account_id: item.account.clone(),
        category: item
            .category
            .as_deref()
            .and_then(|id| lookup.category_name(id)),
        category_id: item.category.clone(),
        cadence: cadence_data(item.cadence),
        amount: item.typical(),
        amount_low: low,
        amount_high: high,
        next_due: item.next_due.map(day_text),
        last_charge_date: last.map(|charge| day_text(charge.date)),
        last_charge_amount: last.map(|charge| charge.amount),
        status: status_data(item.status),
        annual: item.annual(),
        monthly: item.monthly(),
        set_aside: item.is_set_aside,
        any_date: item.any_date,
        origin: item.origin.clone(),
        charges: u32::try_from(item.charges.len()).unwrap_or(u32::MAX),
        flags: flags_data(flags),
    }
}

fn flags_data(flags: Flags) -> RecurringFlagsData {
    RecurringFlagsData {
        new: flags.is_new,
        price_up: flags.is_price_up,
        charged_twice: flags.is_charged_twice,
        missed: flags.is_missed,
        not_seen: flags.is_not_seen,
    }
}

pub(crate) fn due_data(due: &Due, items: &[Item], lookup: &Lookup) -> RecurringDueData {
    let item = items.iter().find(|item| item.id == due.item_id);
    RecurringDueData {
        item_id: due.item_id.clone(),
        name: item.map_or_else(String::new, |item| shown_name(item, lookup)),
        date: day_text(due.date),
        amount: due.amount,
        category_id: item.and_then(|item| item.category.clone()),
        flags: item.map(|item| flags_data(item.flags)).unwrap_or_default(),
    }
}

pub(crate) fn suggestion_data(found: Suggestion, names: SeriesNames) -> RecurringSuggestionData {
    let series = found.series;
    RecurringSuggestionData {
        id: found.id,
        payee: names.payee,
        account: names.account,
        cadence: cadence_data(Some(series.cadence)),
        amount: series.typical,
        // A range's ends by value, as an item's: for payments the lowest charge is the highest value.
        amount_low: series.lowest.min(series.highest),
        amount_high: series.lowest.max(series.highest),
        first: day_text(series.first),
        last: day_text(series.last),
        next_due: day_text(series.next_due),
        confidence: series.confidence.min(100),
        missed_cycles: series.missed_cycles,
        price_steps: series.price_steps,
        annual: series.cadence.annual(series.typical),
        monthly: series.cadence.monthly_equivalent(series.typical),
        transaction_ids: series.charges,
        payee_id: series.payee,
        account_id: series.account,
    }
}
