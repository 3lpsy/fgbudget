use super::Date;

#[test]
fn a_date_reads_both_forms_and_prints_the_client_one() {
    let date: Date = "2026-03-15".parse().unwrap();
    assert_eq!(date.to_yyyymmdd(), 20_260_315);
    assert_eq!(Date::from_yyyymmdd(20_260_315).unwrap(), date);
    assert_eq!(date.to_string(), "2026-03-15");
    assert_eq!((date.year(), date.month(), date.day()), (2026, 3, 15));
    assert_eq!(date.budget_month().unwrap().to_yyyymm(), 202_603);
}

#[test]
fn a_day_that_is_not_on_the_calendar_is_refused() {
    for text in [
        "2026-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-04-31",
        "2026-3-15",
        "20260315",
    ] {
        assert!(text.parse::<Date>().is_err(), "{text}");
    }
    assert!("2024-02-29".parse::<Date>().is_ok());
    assert!("1900-02-29".parse::<Date>().is_err());
    for value in [0, -20_260_315, 20_260_230, 99_999_999_999] {
        assert!(Date::from_yyyymmdd(value).is_err(), "{value}");
    }
}

#[test]
fn dates_order_by_day() {
    let early: Date = "2025-12-31".parse().unwrap();
    let late: Date = "2026-01-01".parse().unwrap();
    assert!(early < late);
}

#[test]
fn days_add_across_months_years_and_leap_days() {
    let date = |text: &str| text.parse::<Date>().unwrap();
    assert_eq!(date("2026-03-15").add_days(-7).unwrap(), date("2026-03-08"));
    assert_eq!(date("2026-03-03").add_days(-7).unwrap(), date("2026-02-24"));
    assert_eq!(date("2024-02-25").add_days(7).unwrap(), date("2024-03-03"));
    assert_eq!(date("2025-12-28").add_days(7).unwrap(), date("2026-01-04"));
    assert_eq!(date("2000-03-01").add_days(-1).unwrap(), date("2000-02-29"));
    assert_eq!(date("2026-01-01").days_until(date("2026-12-31")), 364);
    assert_eq!(date("2026-03-15").days_until(date("2026-03-08")), -7);
    assert!(date("9999-12-31").add_days(1).is_err());
    assert!(date("0001-01-01").add_days(-1).is_err());
}

#[test]
fn a_stored_day_off_the_calendar_reads_as_the_nearest_day_on_it() {
    let read = |stored: i64| Date::from_stored(stored).to_string();
    assert_eq!(read(20_260_315), "2026-03-15");
    // What a client's shape check lets through, and what only a broken peer writes.
    assert_eq!(read(20_260_230), "2026-02-28");
    assert_eq!(read(20_240_231), "2024-02-29");
    assert_eq!(read(20_261_301), "2026-12-01");
    assert_eq!(read(20_260_400), "2026-04-01");
    assert_eq!(read(0), "0001-01-01");
    assert_eq!(read(-5), "0001-01-01");
    assert_eq!(read(i64::MAX), "9999-12-31");
}
