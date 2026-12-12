use chrono::{Datelike, Days, NaiveDate, Weekday};
use fgbudget_rules::Schedule;
use serde_json::Value;

use crate::When;

/// Ten years of days: further than any recurrence a client writes steps.
const HORIZON: usize = 3660;

/// Upstream's `getNextDate`: the first occurrence on or after `from`, moved off a weekend when
/// the recurrence asks; the last occurrence when none is left; a single date as it is.
pub fn next_date(when: &When, from: NaiveDate) -> Option<NaiveDate> {
    match when {
        When::Once(day) => Some(*day),
        When::Recurs(config) => {
            let schedule = Schedule::parse(config).ok()?;
            let found = schedule.next_from(from, HORIZON);
            let found = found.or_else(|| schedule.last_before(from, HORIZON))?;
            Some(off_weekend(found, config))
        }
    }
}

/// First adjusted occurrence on or after `from`, with no fallback to an expired date.
pub fn occurrence_on_or_after(when: &When, from: NaiveDate) -> Option<NaiveDate> {
    let When::Recurs(config) = when else {
        return next_date(when, from).filter(|day| *day >= from);
    };
    let schedule = Schedule::parse(config).ok()?;
    // A weekend moved to Monday can originate up to two days before the search boundary.
    let mut cursor = from.checked_sub_days(Days::new(2)).unwrap_or(from);
    loop {
        let raw = schedule.next_from(cursor, HORIZON)?;
        let adjusted = off_weekend(raw, config);
        if adjusted >= from {
            return Some(adjusted);
        }
        cursor = raw.succ_opt()?;
    }
}

/// The occurrence a weekend rule moved onto `day`, else `day`: where a recurrence anchored on
/// a shown date starts, so its days stay where they were.
pub fn unmoved(when: &When, day: NaiveDate) -> NaiveDate {
    let When::Recurs(config) = when else {
        return day;
    };
    let Ok(schedule) = Schedule::parse(config) else {
        return day;
    };
    let near = day.checked_sub_days(Days::new(2)).unwrap_or(day);
    std::iter::once(day)
        .chain(near.iter_days().take(5))
        .find(|raw| schedule.is_on(*raw) && off_weekend(*raw, config) == day)
        .unwrap_or(day)
}

fn off_weekend(day: NaiveDate, config: &Value) -> NaiveDate {
    if config.get("skipWeekend").and_then(Value::as_bool) != Some(true) {
        return day;
    }
    let is_before = config.get("weekendSolveMode").and_then(Value::as_str) == Some("before");
    let moved = match (day.weekday(), is_before) {
        (Weekday::Sat, true) => day.checked_sub_days(Days::new(1)),
        (Weekday::Sun, true) => day.checked_sub_days(Days::new(2)),
        (Weekday::Sat, false) => day.checked_add_days(Days::new(2)),
        (Weekday::Sun, false) => day.checked_add_days(Days::new(1)),
        _ => Some(day),
    };
    moved.unwrap_or(day)
}

/// A day as `schedules_next_date` stores it: `20261117`.
pub fn to_repr(day: NaiveDate) -> i64 {
    i64::from(day.year()) * 10_000 + i64::from(day.month()) * 100 + i64::from(day.day())
}

pub fn from_repr(repr: i64) -> Option<NaiveDate> {
    let year = i32::try_from(repr / 10_000).ok()?;
    let month = u32::try_from(repr / 100 % 100).ok()?;
    let day = u32::try_from(repr % 100).ok()?;
    NaiveDate::from_ymd_opt(year, month, day)
}
