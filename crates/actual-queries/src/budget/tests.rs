use fgbudget_actual_math::Month;

use super::shift_month;

fn month(text: &str) -> Month {
    text.parse().unwrap()
}

#[test]
fn shifting_crosses_years_both_ways() {
    assert_eq!(shift_month(month("2026-03"), -3).unwrap(), month("2025-12"));
    assert_eq!(shift_month(month("2026-03"), 12).unwrap(), month("2027-03"));
    assert_eq!(shift_month(month("2026-01"), -1).unwrap(), month("2025-12"));
    assert_eq!(shift_month(month("2026-12"), 1).unwrap(), month("2027-01"));
    assert_eq!(shift_month(month("2026-05"), 0).unwrap(), month("2026-05"));
}

#[test]
fn shifting_past_the_calendar_is_refused() {
    assert!(shift_month(month("0001-01"), -1).is_err());
    assert!(shift_month(month("9999-12"), 1).is_err());
}
