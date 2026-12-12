use chrono::{TimeZone, Utc};
use fgbudget_actual_math::Month;
use fgbudget_extractors::ScopeSettings;

use super::get::ensure_near;

#[test]
fn zone_month_view_counts_ahead_from_the_month_it_is_in_the_configured_zone() {
    // 05:30 UTC on March 1 is 23:30 on February 28 in Chicago: a request then is in February.
    let late = Utc.with_ymd_and_hms(2026, 3, 1, 5, 30, 0).unwrap();
    let chicago = ScopeSettings {
        timezone: "America/Chicago".parse().unwrap(),
        ..ScopeSettings::default()
    };
    let there = chicago.now_at(late).unwrap().today;
    let utc = ScopeSettings::default().now_at(late).unwrap().today;
    assert_eq!(there.budget_month().unwrap(), Month::new(2026, 2).unwrap());
    assert_eq!(utc.budget_month().unwrap(), Month::new(2026, 3).unwrap());

    // The view reaches 24 months past this month, which is February there and March in UTC.
    let march_2028 = Month::new(2028, 3).unwrap();
    let ahead = chicago.views.months_ahead;
    assert!(ensure_near(march_2028, utc, ahead).is_ok());
    assert!(ensure_near(march_2028, there, ahead).is_err());
    assert!(ensure_near(Month::new(2028, 2).unwrap(), there, ahead).is_ok());
    // `views.months_ahead` moves the bound, and the refusal says the configured number.
    assert!(ensure_near(march_2028, there, 25).is_ok());
    let refused = ensure_near(Month::new(2026, 9).unwrap(), there, 6).unwrap_err();
    assert!(
        format!("{refused:?}").contains("at most 6 months"),
        "{refused:?}"
    );
}
