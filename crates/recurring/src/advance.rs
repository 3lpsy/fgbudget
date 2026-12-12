use chrono::{Days, NaiveDate};
use fgbudget_actual_schedules::{When, next_date};

use crate::item::{Charge, Item, ItemStatus};

/// A charge this close before the next date pays it, as upstream's schedule service has it.
const PAID_WITHIN_DAYS: u64 = 2;

/// A schedule whose next date moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advance {
    pub schedule_id: String,
    pub next: NaiveDate,
}

/// Whether a linked charge pays the occurrence due on `due`: dated two days before it or later.
pub(crate) fn is_paid(charges: &[Charge], due: NaiveDate) -> bool {
    let from = due.checked_sub_days(Days::new(PAID_WITHIN_DAYS));
    from.is_some_and(|from| charges.iter().any(|charge| charge.date >= from))
}

/// Upstream's `advanceSchedulesService` for a schedule nobody posts: once its next date is
/// paid it becomes the first occurrence on or after today. None when it stays.
pub(crate) fn paid_next(
    when: &When,
    stored: Option<NaiveDate>,
    charges: &[Charge],
    today: NaiveDate,
) -> Option<NaiveDate> {
    let due = stored?;
    if !is_paid(charges, due) {
        return None;
    }
    next_date(when, today).filter(|next| *next != due)
}

/// Whether the server moves this schedule's dates as a client would: upstream skips completed
/// schedules, those it posts transactions for, and those without an open account.
pub(crate) fn is_advanced(item: &Item) -> bool {
    !item.posts_transaction
        && item.is_account_open
        && !matches!(item.status, ItemStatus::Ended | ItemStatus::Cancelled)
}

/// The next dates that linked charges have paid, each with the date it moves to. The item's
/// `next_due` already shows it; this is what is written back to the schedule.
pub fn advances(items: &[Item]) -> Vec<Advance> {
    let moved = items
        .iter()
        .filter(|item| is_advanced(item))
        .filter_map(|item| {
            let next = item.next_due?;
            (item.stored_next != Some(next) && item.stored_next.is_some()).then(|| Advance {
                schedule_id: item.id.clone(),
                next,
            })
        });
    moved.collect()
}
