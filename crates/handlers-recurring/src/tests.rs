use chrono::NaiveDate;
use fgbudget_actual_schedules::{Terms, When, next_date};
use fgbudget_recurring::{Cadence, Suggestion};
use serde_json::json;

/// A stored suggestion as detection writes its payload.
fn suggestion(cadence: &str, first: &str, last: &str, next_due: &str) -> Suggestion {
    let series = serde_json::from_value(json!({
        "payee": "invented-payee", "account": "invented-account", "cadence": cadence,
        "typical": -1200, "lowest": -1200, "highest": -1200,
        "first": first, "last": last, "next_due": next_due,
        "confidence": 95, "missed_cycles": 0, "price_steps": 0, "variable": false,
        "charges": ["first", "second", "last"]
    }))
    .unwrap();
    Suggestion {
        id: "invented-suggestion".to_owned(),
        series,
    }
}

#[test]
fn confirmation_keeps_month_end_when_the_next_occurrence_is_february() {
    let plan = super::decide::plan_of(&suggestion(
        "monthly",
        "2025-11-30",
        "2026-01-31",
        "2026-02-28",
    ));
    assert_eq!(plan.next_date, Some(20260228));
    let terms = Terms::read(&plan.rule.conditions).unwrap();
    assert_eq!(
        next_date(
            terms.when.as_ref().unwrap(),
            NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
        ),
        NaiveDate::from_ymd_opt(2026, 3, 31)
    );
}

#[test]
fn confirmation_keeps_the_suggested_next_date_off_the_month_end() {
    // A 1st-of-month bill first posted early on the 31st, and a yearly one first on February 29.
    for (cadence, first, last, next_due, repr) in [
        (
            "monthly",
            "2025-10-31",
            "2026-01-02",
            "2026-02-02",
            20260202,
        ),
        ("yearly", "2024-02-29", "2025-02-28", "2026-02-28", 20260228),
    ] {
        let plan = super::decide::plan_of(&suggestion(cadence, first, last, next_due));
        assert_eq!(plan.next_date, Some(repr), "{cadence}");
        let terms = Terms::read(&plan.rule.conditions).unwrap();
        let Some(When::Recurs(config)) = terms.when else {
            panic!("a recurring schedule: {cadence}");
        };
        assert_eq!(config["patterns"], json!([]), "{cadence}");
    }
}

#[test]
fn confirmation_keeps_the_detected_month_end_after_february() {
    let series = serde_json::from_value(json!({
        "payee": "invented-payee", "account": "invented-account", "cadence": Cadence::Monthly,
        "typical": -1200, "lowest": -1200, "highest": -1200,
        "first": "2025-12-31", "last": "2026-02-28", "next_due": "2026-03-31",
        "confidence": 95, "missed_cycles": 0, "price_steps": 0, "variable": false,
        "charges": ["december", "january", "february"]
    }))
    .unwrap();
    let suggestion = Suggestion {
        id: "invented-suggestion".to_owned(),
        series,
    };
    let plan = super::decide::plan_of(&suggestion);
    assert_eq!(plan.next_date, Some(20260331));
    let terms = Terms::read(&plan.rule.conditions).unwrap();
    let april = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
    assert_eq!(
        next_date(terms.when.as_ref().unwrap(), april),
        NaiveDate::from_ymd_opt(2026, 4, 30)
    );
}

#[test]
fn confirmation_keeps_a_month_end_series_whose_last_charge_came_late() {
    // Charged on the last day, the latest a day late on February 1: still the month's end.
    let mut found = suggestion("monthly", "2025-10-31", "2026-02-01", "2026-02-28");
    found.series.day_of_month = Some(31);
    let plan = super::decide::plan_of(&found);
    assert_eq!(plan.next_date, Some(20260228));
    let terms = Terms::read(&plan.rule.conditions).unwrap();
    let Some(When::Recurs(config)) = terms.when else {
        panic!("a recurring schedule");
    };
    assert_eq!(config["patterns"], json!([{"type": "day", "value": -1}]));
}
