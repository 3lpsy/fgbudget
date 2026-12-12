use chrono::{Days, NaiveDate};

use crate::cadence::Cadence;
use crate::usual::Usual;

/// A series is stale when two steps and the drift have passed since its last charge: it
/// likely ended.
pub(crate) fn is_stale(cadence: Cadence, last: NaiveDate, today: NaiveDate, drift: u32) -> bool {
    cadence
        .advance(last, 2)
        .and_then(|date| date.checked_add_days(Days::new(u64::from(drift))))
        .is_some_and(|limit| limit < today)
}

/// The first occurrence on the series' usual day after the one `last` paid, that is not more
/// than the drift before `today`. A series that is not stale gets there within two steps.
pub(crate) fn next_due(
    cadence: Cadence,
    last: NaiveDate,
    usual: Usual,
    today: NaiveDate,
    drift: u32,
) -> NaiveDate {
    let paid = usual.paid_by(cadence, last).unwrap_or(last);
    let mut due = last;
    for steps in 1..=3 {
        let Some(date) = usual.step(cadence, paid, steps) else {
            break;
        };
        due = date;
        let grace = date
            .checked_add_days(Days::new(u64::from(drift)))
            .unwrap_or(date);
        if grace >= today {
            break;
        }
    }
    due
}
