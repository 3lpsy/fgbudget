use chrono::{Days, NaiveDate};
use fgbudget_recurring_detect::Cadence;

use crate::advance::is_paid;
use crate::item::{Charge, Flags, Item, ItemStatus, PriceChange};
use crate::settings::RecurringSettings;

const NEW_DAYS: u64 = 30;

/// Whether `to` is beyond `from` by more than the tolerance, as a cost: amounts are negative.
fn is_step(from: i64, to: i64, tolerance_percent: u32) -> bool {
    let (from, to) = (from.unsigned_abs(), to.unsigned_abs());
    let band = from.saturating_mul(u64::from(tolerance_percent)) / 100;
    to.abs_diff(from) > band
}

/// Every time the amount left its level by more than the tolerance, oldest first.
pub(crate) fn price_changes(charges: &[Charge], tolerance_percent: u32) -> Vec<PriceChange> {
    let mut changes = Vec::new();
    let mut level = match charges.first() {
        Some(first) => first.amount,
        None => return changes,
    };
    for charge in charges.iter().skip(1) {
        if is_step(level, charge.amount, tolerance_percent) {
            changes.push(PriceChange {
                date: charge.date,
                from: level,
                to: charge.amount,
            });
            level = charge.amount;
        }
    }
    changes
}

fn cycle_days(cadence: Option<Cadence>) -> u64 {
    cadence.map_or(30, |cadence| u64::from(cadence.typical_days()))
}

fn days_between(from: NaiveDate, to: NaiveDate) -> i64 {
    (to - from).num_days()
}

/// The flags of one item on `today`. `made` is the day its row was first stored.
pub(crate) fn flags(
    item: &Item,
    made: Option<NaiveDate>,
    today: NaiveDate,
    settings: &RecurringSettings,
) -> Flags {
    if item.status != ItemStatus::Active {
        return Flags::default();
    }
    let cycle = cycle_days(item.cadence);
    let last_two = item
        .charges
        .len()
        .checked_sub(2)
        .map(|at| &item.charges[at..]);
    let is_charged_twice = last_two.is_some_and(|pair| {
        let apart = days_between(pair[0].date, pair[1].date).unsigned_abs();
        // A weekly item is charged every seven days; twice means the same few days.
        apart < (cycle / 2).max(2)
    });
    let is_price_up = item.price_changes.last().is_some_and(|change| {
        let is_latest = item
            .charges
            .last()
            .is_some_and(|last| last.date == change.date);
        is_latest && change.to.unsigned_abs() > change.from.unsigned_abs()
    });
    let grace = Days::new(u64::from(settings.missed_grace_days));
    // Unpaid past its date and the grace: a paid date has already moved on.
    let is_missed = item.next_due.is_some_and(|due| {
        let is_past = due
            .checked_add_days(grace)
            .is_some_and(|limit| limit < today);
        is_past && !is_paid(&item.charges, due)
    });
    let since = item.charges.last().map(|last| last.date).or(made);
    let is_not_seen = since.is_some_and(|since| {
        u64::try_from(days_between(since, today)).is_ok_and(|days| days > cycle * 3)
    });
    let is_new = made.is_some_and(|made| {
        u64::try_from(days_between(made, today)).is_ok_and(|days| days <= NEW_DAYS)
    });
    Flags {
        is_new,
        is_price_up,
        is_charged_twice,
        is_missed,
        is_not_seen,
    }
}
