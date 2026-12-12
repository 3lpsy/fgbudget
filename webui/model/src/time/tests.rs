use super::{Date, Month, ago, set_date_format};

#[test]
fn months_parse_print_and_step_across_years() {
    let month: Month = "2026-11".parse().unwrap();
    assert_eq!(month.to_string(), "2026-11");
    assert_eq!(month.title(), "November 2026");
    assert_eq!(month.short_title(), "Nov 2026");
    assert_eq!(month.plus(2).to_string(), "2027-01");
    assert_eq!(month.plus(-11).to_string(), "2025-12");
    assert_eq!(month.next().since(month.previous()), 2);
    assert_eq!(month.yyyymm(), 202_611);
    for bad in ["2026-13", "2026-1", "26-11", "2026/11", "0000-01", ""] {
        assert!(bad.parse::<Month>().is_err(), "{bad}");
    }
}

#[test]
fn dates_know_their_weekday_and_refuse_days_that_do_not_exist() {
    let today: Date = "2026-11-16".parse().unwrap();
    assert_eq!(today.weekday(), "Mon");
    assert_eq!(today.label(today), "Today, Mon Nov 16");
    assert_eq!(
        "2026-11-14".parse::<Date>().unwrap().label(today),
        "Sat Nov 14"
    );
    assert_eq!("1970-01-01".parse::<Date>().unwrap().days(), 0);
    assert_eq!("2024-02-29".parse::<Date>().unwrap().weekday(), "Thu");
    for bad in [
        "2026-02-29",
        "2026-11-31",
        "2026-11-1",
        "2026-11",
        "2026-00-10",
    ] {
        assert!(bad.parse::<Date>().is_err(), "{bad}");
    }
}

#[test]
fn dates_and_months_travel_as_text() {
    let date: Date = serde_json::from_str("\"2026-11-16\"").unwrap();
    assert_eq!(serde_json::to_string(&date).unwrap(), "\"2026-11-16\"");
    assert_eq!(serde_json::to_string(&date.month()).unwrap(), "\"2026-11\"");
    assert!(serde_json::from_str::<Month>("\"2026-14\"").is_err());
}

#[test]
fn elapsed_time_reads_in_its_largest_unit() {
    assert_eq!(ago(1_000, 990), "just now");
    assert_eq!(ago(1_000, 520), "8 min ago");
    assert_eq!(ago(10_000, 0), "2 hours ago");
    assert_eq!(ago(3 * 86_400 + 5, 0), "3 days ago");
    assert_eq!(ago(0, 50), "just now");
}

#[test]
fn a_clock_reads_the_viewers_day_from_unix_time_and_their_offset() {
    use super::Clock;
    for text in ["1970-01-01", "2024-02-29", "2026-11-16", "2026-12-31"] {
        let date: Date = text.parse().unwrap();
        assert_eq!(Date::from_days(date.days()), date, "{text}");
    }
    let noon: Date = "2026-11-16".parse().unwrap();
    let late = noon.unix() + 23 * 3_600;
    assert_eq!(Clock::at(late, 0).today, noon);
    assert_eq!(Clock::at(late, 2 * 3_600).today.to_string(), "2026-11-17");
    assert_eq!(
        Clock::at(noon.unix(), -3_600).today.to_string(),
        "2026-11-15"
    );
}

#[test]
fn word_dates_follow_the_order_of_the_budgets_date_format() {
    let day: Date = "2027-03-01".parse().unwrap();
    assert_eq!(
        (day.short(), day.with_year()),
        ("Mar 1".into(), "Mar 1, 2027".into())
    );
    set_date_format("dd.MM.yyyy");
    assert_eq!(
        (day.short(), day.with_year()),
        ("1 Mar".into(), "1 Mar 2027".into())
    );
    assert_eq!(day.label(day), "Today, Mon 1 Mar");
    set_date_format("yyyy-MM-dd");
    assert_eq!(day.short(), "Mar 1");
}

#[test]
fn entered_dates_follow_the_budget_and_validate_the_calendar() {
    let day: Date = "2024-02-29".parse().unwrap();
    for (pattern, shown) in [
        ("MM/dd/yyyy", "02/29/2024"),
        ("dd/MM/yyyy", "29/02/2024"),
        ("MM.dd.yyyy", "02.29.2024"),
        ("dd.MM.yyyy", "29.02.2024"),
        ("dd-MM-yyyy", "29-02-2024"),
        ("yyyy-MM-dd", "2024-02-29"),
    ] {
        set_date_format(pattern);
        assert_eq!(day.for_input(), shown);
        assert_eq!(Date::from_input(shown), Ok(day));
        assert!(Date::from_input(&shown.replace("2024", "2023")).is_err());
    }
    set_date_format("MM/dd/yyyy");
}
