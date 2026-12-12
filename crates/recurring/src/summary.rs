use std::collections::BTreeMap;

use chrono::{Days, NaiveDate};
use fgbudget_actual_schedules::occurrence_on_or_after;
use fgbudget_recurring_detect::Cadence;

use crate::item::{Item, ItemStatus};

/// More occurrences than a weekly item has in the longest window asked for.
const MAX_OCCURRENCES: usize = 60;

/// One occurrence that falls due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub item_id: String,
    pub date: NaiveDate,
    pub amount: i64,
}

/// The totals of a budget's recurring items.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    pub active: u32,
    pub paused: u32,
    pub cancelled: u32,
    pub ended: u32,
    /// Active items with any flag but `new`.
    pub flagged: u32,
    pub due_7_count: u32,
    pub due_7_amount: i64,
    pub due_30_count: u32,
    pub due_30_amount: i64,
}

/// An item's occurrences through `until`: an overdue next date once, then each one from today.
fn occurrences(item: &Item, today: NaiveDate, until: NaiveDate) -> Vec<NaiveDate> {
    let mut found = Vec::new();
    let mut at = item.next_due;
    // A missed date stays the next one until a charge pays it; the dates it passed are left out.
    if let Some(missed) = at.filter(|next| *next < today) {
        if missed <= until {
            found.push(missed);
        }
        at = occurrence_on_or_after(&item.when, today);
    }
    while let Some(due) = at.filter(|due| *due <= until) {
        if found.len() >= MAX_OCCURRENCES {
            break;
        }
        found.push(due);
        let after = due.checked_add_days(Days::new(1));
        at = after
            .and_then(|after| occurrence_on_or_after(&item.when, after))
            .filter(|following| *following > due);
    }
    found
}

/// What falls due through `days` from today, soonest first; what is overdue comes first.
pub fn upcoming(items: &[Item], today: NaiveDate, days: u32) -> Vec<Due> {
    let until = today
        .checked_add_days(Days::new(u64::from(days)))
        .unwrap_or(today);
    let mut due: Vec<Due> = items
        .iter()
        .filter(|item| item.is_running())
        .flat_map(|item| {
            occurrences(item, today, until).into_iter().map(|date| Due {
                item_id: item.id.clone(),
                date,
                amount: item.typical(),
            })
        })
        .collect();
    due.sort_by(|a, b| (a.date, &a.item_id).cmp(&(b.date, &b.item_id)));
    due
}

impl Summary {
    pub fn of(items: &[Item], today: NaiveDate) -> Self {
        let mut summary = Self::default();
        for item in items {
            match item.status {
                ItemStatus::Active => summary.active += 1,
                ItemStatus::Paused => summary.paused += 1,
                ItemStatus::Cancelled => summary.cancelled += 1,
                ItemStatus::Ended => summary.ended += 1,
            }
            if !item.is_running() {
                continue;
            }
            let flags = item.flags;
            let is_flagged =
                flags.is_price_up || flags.is_charged_twice || flags.is_missed || flags.is_not_seen;
            summary.flagged += u32::from(is_flagged);
        }
        for due in upcoming(items, today, 30) {
            summary.due_30_count += 1;
            summary.due_30_amount += due.amount;
            if (due.date - today).num_days() <= 7 {
                summary.due_7_count += 1;
                summary.due_7_amount += due.amount;
            }
        }
        summary
    }
}

/// What one category has committed to recurring items in a month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commitment {
    pub category: String,
    /// Signed minor units.
    pub committed: i64,
    /// What is still due in the month, soonest first.
    pub due: Vec<Due>,
}

/// Whether an item's cost is spread over every month: it recurs at least monthly, or a person
/// asked to set it aside monthly.
fn is_spread(item: &Item) -> bool {
    let is_frequent = matches!(
        item.cadence,
        Some(Cadence::Weekly | Cadence::EveryTwoWeeks | Cadence::EveryFourWeeks | Cadence::Monthly)
    );
    is_frequent || item.is_set_aside
}

/// How many times the recurrence falls in `first..=last`, paid or not.
fn falls_in(item: &Item, first: NaiveDate, last: NaiveDate) -> i64 {
    let mut count = 0;
    let mut at = occurrence_on_or_after(&item.when, first);
    while let Some(day) = at.filter(|day| *day >= first && *day <= last) {
        count += 1;
        if count >= MAX_OCCURRENCES as i64 {
            break;
        }
        at = day
            .checked_add_days(Days::new(1))
            .and_then(|after| occurrence_on_or_after(&item.when, after))
            .filter(|next| *next > day);
    }
    count
}

/// Per category, by id: the monthly equivalent of the items spread over every month, plus
/// the full amount of any other item whose recurrence falls in the month. `due` is what is
/// still to pay in it, as `upcoming` counts it from `today`.
pub fn commitments(
    items: &[Item],
    today: NaiveDate,
    (first, last): (NaiveDate, NaiveDate),
) -> Vec<Commitment> {
    let mut found: BTreeMap<&str, Commitment> = BTreeMap::new();
    for item in items.iter().filter(|item| item.is_running()) {
        let Some(category) = item.category.as_deref() else {
            continue;
        };
        let due: Vec<Due> = occurrences(item, today, last)
            .into_iter()
            .filter(|date| *date >= first)
            .map(|date| Due {
                item_id: item.id.clone(),
                date,
                amount: item.typical(),
            })
            .collect();
        let committed = if is_spread(item) {
            item.monthly().unwrap_or(0)
        } else {
            item.typical().saturating_mul(falls_in(item, first, last))
        };
        let entry = found.entry(category).or_insert_with(|| Commitment {
            category: category.to_owned(),
            committed: 0,
            due: Vec::new(),
        });
        entry.committed += committed;
        entry.due.extend(due);
    }
    let mut all: Vec<Commitment> = found.into_values().collect();
    for commitment in &mut all {
        commitment
            .due
            .sort_by(|a, b| (a.date, &a.item_id).cmp(&(b.date, &b.item_id)));
    }
    all.retain(|commitment| commitment.committed != 0 || !commitment.due.is_empty());
    all
}
