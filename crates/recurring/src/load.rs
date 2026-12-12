use std::collections::{HashMap, HashSet};

use chrono::{Days, NaiveDate};
use fgbudget_actual_queries::{
    ChargeRow, Date, StoredSchedule, accounts, linked_charges, stored_schedules,
};
use fgbudget_actual_schedules::{Recurs, Terms, When, from_repr, next_date};
use fgbudget_orm::recurring_item::{self, Status};
use fgbudget_queries::recurring_items;
use sea_orm::ConnectionTrait;

use crate::advance::{is_advanced, paid_next};
use crate::cadence::cadence_of;
use crate::figures::{flags, price_changes};
use crate::item::{Charge, Flags, Item, ItemStatus};
use crate::{RecurringError, RecurringSettings};

/// A budget's day as a calendar day; none only for a day chrono cannot hold.
pub fn day_of(date: Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(i32::try_from(date.year()).ok()?, date.month(), date.day())
}

/// A calendar day as a budget stores it.
pub fn date_of(day: NaiveDate) -> Result<Date, RecurringError> {
    use chrono::Datelike;
    let year = u32::try_from(day.year()).map_err(|_| RecurringError::Invalid("date"))?;
    Date::new(year, day.month(), day.day()).map_err(|_| RecurringError::Invalid("date"))
}

/// The category most of the charges carry: where the item has been filed.
fn usual_category(charges: &[Charge]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for category in charges
        .iter()
        .filter_map(|charge| charge.category.as_deref())
    {
        *counts.entry(category).or_default() += 1;
    }
    let most = counts.into_iter().max_by_key(|(id, count)| (*count, *id));
    most.map(|(id, _)| id.to_owned())
}

fn status_of(kept: Option<&recurring_item::Model>, is_completed: bool) -> ItemStatus {
    let kept = kept.and_then(|row| Status::parse(&row.status));
    match (kept, is_completed) {
        (Some(Status::Cancelled), _) => ItemStatus::Cancelled,
        (_, true) => ItemStatus::Ended,
        (Some(Status::Paused), _) => ItemStatus::Paused,
        _ => ItemStatus::Active,
    }
}

/// What one schedule's item is read from.
struct Read<'a> {
    stored: StoredSchedule,
    kept: Option<&'a recurring_item::Model>,
    charges: Vec<Charge>,
    open_accounts: &'a HashSet<String>,
}

fn item(read: Read<'_>, today: NaiveDate, settings: &RecurringSettings) -> Option<Item> {
    let Read {
        stored,
        kept,
        charges,
        open_accounts,
    } = read;
    let terms = Terms::read(&stored.conditions).ok()?;
    // A schedule for one day is a reminder, not a recurring item.
    let when @ When::Recurs(_) = terms.when? else {
        return None;
    };
    let cadence = match &when {
        When::Recurs(config) => Recurs::of(config).as_ref().and_then(cadence_of),
        When::Once(_) => None,
    };
    let stored_next = stored.next_date.and_then(from_repr);
    let category = kept.map_or_else(|| usual_category(&charges), |row| row.category_id.clone());
    let is_account_open = terms
        .account
        .as_deref()
        .is_some_and(|id| open_accounts.contains(id));
    let mut item = Item {
        id: stored.id,
        name: stored.name.filter(|name| !name.trim().is_empty()),
        payee: terms.payee,
        account: terms.account,
        category,
        cadence,
        amount: terms.amount,
        next_due: stored_next.or_else(|| next_date(&when, today)),
        when,
        stored_next,
        status: status_of(kept, stored.is_completed),
        is_set_aside: kept.is_some_and(|row| row.set_aside),
        any_date: kept.is_some_and(|row| row.any_date),
        origin: kept.map_or_else(|| "client".to_owned(), |row| row.origin.clone()),
        posts_transaction: stored.posts_transaction,
        is_account_open,
        made: kept.map(|row| row.created_at.date_naive()),
        price_changes: price_changes(&charges, settings.amount_tolerance_percent),
        charges,
        flags: Flags::default(),
    };
    if is_advanced(&item) {
        let paid = paid_next(&item.when, item.stored_next, &item.charges, today);
        item.next_due = paid.or(item.next_due);
    }
    item.flags = flags(&item, item.made, today, settings);
    Some(item)
}

/// Every recurring schedule of a budget as an item: four statements however many there are
/// (the schedules with their rules, the accounts, what the server keeps, the linked charges).
pub async fn load<S: ConnectionTrait, B: ConnectionTrait>(
    server: &S,
    budget: &B,
    file_id: &str,
    today: NaiveDate,
    settings: &RecurringSettings,
) -> Result<Vec<Item>, RecurringError> {
    let schedules = stored_schedules(budget).await?;
    if schedules.is_empty() {
        return Ok(Vec::new());
    }
    let open_accounts: HashSet<String> = accounts(budget)
        .await?
        .into_iter()
        .filter(|account| !account.closed)
        .map(|account| account.id)
        .collect();
    let kept = recurring_items(server, file_id).await?;
    let kept: HashMap<&str, &recurring_item::Model> = kept
        .iter()
        .map(|row| (row.schedule_id.as_str(), row))
        .collect();
    let since = today
        .checked_sub_days(Days::new(u64::from(settings.history_days)))
        .unwrap_or(today);
    let mut linked: HashMap<String, Vec<Charge>> = HashMap::new();
    for row in linked_charges(budget, date_of(since)?).await? {
        let ChargeRow {
            id,
            date,
            amount,
            category,
            schedule,
            ..
        } = row;
        let (Some(schedule), Some(date)) = (schedule, day_of(date)) else {
            continue;
        };
        linked.entry(schedule).or_default().push(Charge {
            id,
            date,
            amount,
            category,
        });
    }
    let items = schedules.into_iter().filter_map(|stored| {
        let read = Read {
            charges: linked.remove(&stored.id).unwrap_or_default(),
            kept: kept.get(stored.id.as_str()).copied(),
            open_accounts: &open_accounts,
            stored,
        };
        item(read, today, settings)
    });
    Ok(items.collect())
}
