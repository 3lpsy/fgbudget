use chrono::{NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;

use crate::{day_of, local_day, millis_of, naive_day, now_of};

#[test]
fn a_moment_is_its_milliseconds_and_its_day_in_the_zone() {
    let at = Utc.with_ymd_and_hms(2026, 3, 5, 23, 59, 58).unwrap();
    let now = now_of(Tz::UTC, at).unwrap();
    assert_eq!(now.millis, 1_772_755_198_000);
    assert_eq!(now.today.to_string(), "2026-03-05");
    assert_eq!(millis_of(Utc.timestamp_opt(-5, 0).unwrap()), 0);
}

#[test]
fn half_past_eleven_at_night_in_chicago_is_still_that_day_there() {
    // 05:30 UTC on March 1 is 23:30 on February 28 in Chicago: another day and another month.
    let at = Utc.with_ymd_and_hms(2026, 3, 1, 5, 30, 0).unwrap();
    let chicago = Tz::America__Chicago;
    assert_eq!(local_day(Tz::UTC, at).to_string(), "2026-03-01");
    assert_eq!(local_day(chicago, at).to_string(), "2026-02-28");
    let now = now_of(chicago, at).unwrap();
    assert_eq!(now.today.to_string(), "2026-02-28");
    assert_eq!(now.millis, now_of(Tz::UTC, at).unwrap().millis);
    // East of UTC the day turns first.
    let evening = Utc.with_ymd_and_hms(2026, 3, 1, 12, 30, 0).unwrap();
    assert_eq!(
        local_day(Tz::Pacific__Auckland, evening).to_string(),
        "2026-03-02"
    );
}

#[test]
fn days_convert_both_ways() {
    let day = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
    let stored = day_of(day).unwrap();
    assert_eq!(stored.to_yyyymmdd(), 20_240_229);
    assert_eq!(naive_day(stored), Some(day));
    assert!(day_of(NaiveDate::from_ymd_opt(-4, 1, 1).unwrap()).is_err());
}
