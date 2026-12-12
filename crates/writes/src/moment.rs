use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;
use fgbudget_actual_queries::{Date, InvalidDate};
use fgbudget_changes::Now;

/// Wall time in milliseconds, as sync messages and sort orders count it.
pub fn millis_of(at: DateTime<Utc>) -> u64 {
    u64::try_from(at.timestamp_millis()).unwrap_or(0)
}

/// The calendar day a moment falls on in a zone. Every "today" and every date window of the
/// server comes from here, with the configured `timezone`: no caller reads UTC or the host's zone.
pub fn local_day(zone: Tz, at: DateTime<Utc>) -> NaiveDate {
    at.with_timezone(&zone).date_naive()
}

/// A calendar day as a budget stores it.
pub fn day_of(day: NaiveDate) -> Result<Date, InvalidDate> {
    let year = u32::try_from(day.year()).map_err(|_| InvalidDate)?;
    Date::new(year, day.month(), day.day())
}

/// The other way; none only for a day chrono cannot hold.
pub fn naive_day(day: Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(i32::try_from(day.year()).ok()?, day.month(), day.day())
}

/// The moment a change is built at, for `fgbudget-changes`: wall time, and today in the zone.
pub fn now_of(zone: Tz, at: DateTime<Utc>) -> Result<Now, InvalidDate> {
    Ok(Now {
        millis: millis_of(at),
        today: day_of(local_day(zone, at))?,
    })
}
