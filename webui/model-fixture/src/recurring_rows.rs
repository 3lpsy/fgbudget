//! What the pretend server keeps for each recurring item and suggestion, and the calendar
//! arithmetic their figures share. The rules are the server's (`crates/recurring`).
use fgbudget_webui_model::{
    Date, Id, RecurringCadence, RecurringPriceChange, RecurringStatus, RecurringSuggestion,
};

/// One recurring item: the schedule and what the server keeps beside it.
pub(super) struct RecurringRow {
    pub id: Id,
    /// Its own name; the payee's shows when there is none.
    pub name: Option<String>,
    pub payee_id: Option<Id>,
    pub account_id: Option<Id>,
    pub category_id: Option<Id>,
    pub cadence: RecurringCadence,
    /// The range's ends, lowest first, equal for a fixed price.
    pub low: i64,
    pub high: i64,
    /// A day the recurrence falls on; every later date follows from it.
    pub anchor: Date,
    pub next_due: Option<Date>,
    pub status: RecurringStatus,
    pub set_aside: bool,
    pub any_date: bool,
    /// `detected`, `manual` or `client`.
    pub origin: &'static str,
    /// The day it was added or confirmed, which `new` and `not_seen` count from.
    pub made: Date,
    /// The transactions linked to it; one that is gone is no charge.
    pub links: Vec<Id>,
    pub price_changes: Vec<RecurringPriceChange>,
}

impl RecurringRow {
    /// The one figure a charge is expected to be: the middle of the range.
    pub fn typical(&self) -> i64 {
        (self.low + self.high) / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SuggestionState {
    Open,
    Confirmed,
    Dismissed,
}

/// A series detection found, as the server stores it.
pub(super) struct SuggestionRow {
    pub suggestion: RecurringSuggestion,
    pub state: SuggestionState,
}

/// How many times a year it recurs; none for a recurrence the seven do not name.
pub(super) fn per_year(cadence: RecurringCadence) -> Option<i64> {
    Some(match cadence {
        RecurringCadence::Weekly => 52,
        RecurringCadence::EveryTwoWeeks => 26,
        RecurringCadence::EveryFourWeeks => 13,
        RecurringCadence::Monthly => 12,
        RecurringCadence::Quarterly => 4,
        RecurringCadence::TwiceAYear => 2,
        RecurringCadence::Yearly => 1,
        RecurringCadence::Other => return None,
    })
}

/// What a year of charges of `amount` costs.
pub(super) fn annual(cadence: RecurringCadence, amount: i64) -> Option<i64> {
    per_year(cadence).map(|times| amount.saturating_mul(times))
}

/// A year's cost over twelve months, rounded half away from zero as the server rounds it.
pub(super) fn monthly(cadence: RecurringCadence, amount: i64) -> Option<i64> {
    let scaled = i128::from(amount) * i128::from(per_year(cadence)?);
    let rounded = (scaled.abs() * 2 + 12) / 24 * scaled.signum();
    Some(i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX }))
}

/// The usual days between two charges; a month for a recurrence the seven do not name.
pub(super) fn cycle_days(cadence: RecurringCadence) -> i64 {
    match cadence {
        RecurringCadence::Weekly => 7,
        RecurringCadence::EveryTwoWeeks => 14,
        RecurringCadence::EveryFourWeeks => 28,
        RecurringCadence::Monthly | RecurringCadence::Other => 30,
        RecurringCadence::Quarterly => 91,
        RecurringCadence::TwiceAYear => 182,
        RecurringCadence::Yearly => 365,
    }
}

enum Step {
    Days(i64),
    Months(i32),
}

fn step(cadence: RecurringCadence) -> Option<Step> {
    Some(match cadence {
        RecurringCadence::Weekly => Step::Days(7),
        RecurringCadence::EveryTwoWeeks => Step::Days(14),
        RecurringCadence::EveryFourWeeks => Step::Days(28),
        RecurringCadence::Monthly => Step::Months(1),
        RecurringCadence::Quarterly => Step::Months(3),
        RecurringCadence::TwiceAYear => Step::Months(6),
        RecurringCadence::Yearly => Step::Months(12),
        RecurringCadence::Other => return None,
    })
}

/// The first day of the recurrence from `anchor` after `day`. None for `Other`, whose dates
/// only the Actual client that wrote it knows: the fixture shows its next date alone.
pub(super) fn following(cadence: RecurringCadence, anchor: Date, day: Date) -> Option<Date> {
    match step(cadence)? {
        Step::Days(period) => {
            let gap = day.days() - anchor.days();
            let count = if gap < 0 { 0 } else { gap / period + 1 };
            Some(Date::from_days(anchor.days() + count * period))
        }
        Step::Months(months) => {
            // A day past the 28th is written as the month's last day.
            let wanted = if anchor.day() > 28 { 31 } else { anchor.day() };
            let first = day.month().since(anchor.month()).max(0) / months;
            // The month the first step lands in is at most `day`'s, so two more steps pass it.
            (first..first + 3)
                .map(|count| {
                    let month = anchor.month().plus(count * months);
                    Date::clamped(month.year(), month.month(), wanted)
                })
                .find(|at| *at > day)
        }
    }
}

/// The first day of the recurrence on or after `day`.
pub(super) fn on_or_after(cadence: RecurringCadence, anchor: Date, day: Date) -> Option<Date> {
    following(cadence, anchor, Date::from_days(day.days() - 1))
}
