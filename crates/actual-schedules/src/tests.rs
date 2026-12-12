use chrono::NaiveDate;
use serde_json::{Value, json};

use crate::{Amount, Frequency, Recurs, Terms, When, from_repr, link_actions, next_date, to_repr};

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("a real day")
}

fn monthly(start: NaiveDate, interval: u32) -> Recurs {
    Recurs {
        start,
        frequency: Frequency::Monthly,
        interval,
    }
}

#[test]
fn terms_survive_a_round_trip_with_conditions_they_do_not_know() {
    let recurs = monthly(day(2026, 1, 15), 1);
    let terms = Terms {
        payee: Some("payee-stream".to_owned()),
        account: Some("account-card".to_owned()),
        amount: Some(Amount::Between(-1800, -1200)),
        when: Some(When::Recurs(recurs.config())),
        others: vec![json!({"op": "contains", "field": "notes", "value": "plan"})],
    };
    let stored = terms.write();
    assert_eq!(Terms::read(&stored), Ok(terms));
    let list: Value = serde_json::from_str(&stored).expect("json");
    assert_eq!(list[0]["field"], "description");
    assert_eq!(list[1]["field"], "acct");
    assert_eq!(list[2]["value"]["num1"], -1800);
    assert_eq!(list[3]["op"], "isapprox");
}

#[test]
fn a_client_written_rule_is_read_by_its_public_field_names_too() {
    let stored = r#"[{"op":"is","field":"payee","value":"p1"},
        {"op":"isapprox","field":"amount","value":-999},
        {"op":"is","field":"date","value":"2026-12-01"}]"#;
    let terms = Terms::read(stored).expect("terms");
    assert_eq!(terms.payee.as_deref(), Some("p1"));
    assert_eq!(terms.amount, Some(Amount::About(-999)));
    assert_eq!(terms.when, Some(When::Once(day(2026, 12, 1))));
    assert!(Terms::read("{}").is_err());
    assert!(Terms::read(r#"[{"op":"is","field":"amount","value":"ten"}]"#).is_err());
}

#[test]
fn only_the_operators_upstream_reads_fill_the_four_terms() {
    let stored = r#"[{"op":"oneOf","field":"description","value":["p1","p2"]},
        {"op":"is","field":"description","value":"p3"},
        {"op":"gt","field":"amount","value":-500},
        {"op":"isbetween","field":"amount","value":{"num1":-900,"num2":-700}},
        {"op":"isafter","field":"date","value":"2026-01-01"}]"#;
    let terms = Terms::read(stored).expect("terms");
    assert_eq!(terms.payee.as_deref(), Some("p3"));
    assert_eq!(terms.amount, Some(Amount::Between(-900, -700)));
    assert_eq!(terms.when, None);
    assert_eq!(terms.others.len(), 3);
    // What fgbudget does not read survives a write untouched.
    let again = Terms::read(&terms.write()).expect("terms");
    assert_eq!(again, terms);
}

#[test]
fn the_next_date_is_the_first_occurrence_on_or_after_a_day() {
    let when = When::Recurs(monthly(day(2026, 1, 15), 1).config());
    assert_eq!(next_date(&when, day(2026, 11, 15)), Some(day(2026, 11, 15)));
    assert_eq!(next_date(&when, day(2026, 11, 16)), Some(day(2026, 12, 15)));
    let quarterly = When::Recurs(monthly(day(2026, 1, 15), 3).config());
    assert_eq!(
        next_date(&quarterly, day(2026, 2, 1)),
        Some(day(2026, 4, 15))
    );
    let yearly = Recurs {
        start: day(2025, 3, 9),
        frequency: Frequency::Yearly,
        interval: 1,
    };
    let yearly = When::Recurs(yearly.config());
    assert_eq!(next_date(&yearly, day(2026, 3, 10)), Some(day(2027, 3, 9)));
    let fortnight = Recurs {
        start: day(2026, 11, 2),
        frequency: Frequency::Weekly,
        interval: 2,
    };
    let fortnight = When::Recurs(fortnight.config());
    assert_eq!(
        next_date(&fortnight, day(2026, 11, 3)),
        Some(day(2026, 11, 16))
    );
}

#[test]
fn a_start_late_in_the_month_falls_on_each_months_last_day() {
    let recurs = monthly(day(2026, 1, 31), 1);
    let config = recurs.config();
    assert_eq!(config["patterns"][0]["value"], -1);
    assert_eq!(Recurs::of(&config), Some(recurs));
    let when = When::Recurs(config);
    assert_eq!(next_date(&when, day(2026, 2, 1)), Some(day(2026, 2, 28)));
    assert_eq!(next_date(&when, day(2026, 4, 1)), Some(day(2026, 4, 30)));
}

#[test]
fn a_weekend_is_skipped_only_when_the_recurrence_says_so() {
    // 15 November 2026 is a Sunday.
    let mut config = monthly(day(2026, 1, 15), 1).config();
    let plain = When::Recurs(config.clone());
    assert_eq!(next_date(&plain, day(2026, 11, 1)), Some(day(2026, 11, 15)));
    config["skipWeekend"] = json!(true);
    let after = When::Recurs(config.clone());
    assert_eq!(next_date(&after, day(2026, 11, 1)), Some(day(2026, 11, 16)));
    config["weekendSolveMode"] = json!("before");
    let before = When::Recurs(config);
    assert_eq!(
        next_date(&before, day(2026, 11, 1)),
        Some(day(2026, 11, 13))
    );
}

#[test]
fn a_recurrence_that_ran_out_gives_its_last_date() {
    let mut config = monthly(day(2026, 1, 15), 1).config();
    config["endMode"] = json!("after_n_occurrences");
    config["endOccurrences"] = json!(2);
    assert_eq!(Recurs::of(&config), None);
    let when = When::Recurs(config);
    assert_eq!(next_date(&when, day(2026, 6, 1)), Some(day(2026, 2, 15)));
    assert_eq!(
        next_date(&When::Once(day(2026, 5, 5)), day(2026, 6, 1)),
        Some(day(2026, 5, 5))
    );
}

#[test]
fn days_are_stored_as_eight_digits() {
    assert_eq!(to_repr(day(2026, 11, 7)), 20_261_107);
    assert_eq!(from_repr(20_261_107), Some(day(2026, 11, 7)));
    assert_eq!(from_repr(20_261_340), None);
    let actions: Value = serde_json::from_str(&link_actions("s1")).expect("json");
    assert_eq!(actions[0]["op"], "link-schedule");
    assert_eq!(actions[0]["value"], "s1");
}

#[test]
fn adjusted_occurrences_respect_boundaries_and_expiry() {
    use crate::occurrence_on_or_after;

    let mut config = monthly(day(2026, 1, 1), 1).config();
    config["skipWeekend"] = json!(true);
    // November 1 is Sunday; its adjusted Monday still belongs in a search from Monday.
    let after = When::Recurs(config.clone());
    assert_eq!(
        occurrence_on_or_after(&after, day(2026, 11, 2)),
        Some(day(2026, 11, 2))
    );
    config["weekendSolveMode"] = json!("before");
    let before = When::Recurs(config.clone());
    assert_eq!(
        occurrence_on_or_after(&before, day(2026, 11, 1)),
        Some(day(2026, 12, 1))
    );
    config["endMode"] = json!("after_n_occurrences");
    config["endOccurrences"] = json!(11);
    assert_eq!(
        occurrence_on_or_after(&When::Recurs(config), day(2026, 11, 1)),
        None
    );
}

#[test]
fn an_approximate_amount_reaches_upstreams_rounded_share() {
    // 7.5% of 1010 is 75.75, which upstream's Math.round makes 76.
    let about = Amount::About(-1010);
    assert!(about.is_match(-1086) && about.is_match(-934));
    assert!(!about.is_match(-1087) && !about.is_match(-933));
    assert!(Amount::Is(-1200).is_match(-1200) && !Amount::Is(-1200).is_match(-1201));
    let range = Amount::Between(-1800, -1200);
    assert!(range.is_match(-1800) && range.is_match(-1200) && !range.is_match(-1199));
}

#[test]
fn a_recurrence_written_over_a_client_config_keeps_its_weekend_rule() {
    let mut client = monthly(day(2026, 1, 15), 1).config();
    client["skipWeekend"] = json!(true);
    client["weekendSolveMode"] = json!("before");
    client["patterns"] = json!([{"type": "SU", "value": 2}]);
    client["endMode"] = json!("on_date");
    client["fromNewerClient"] = json!("kept");
    let recurs = monthly(day(2026, 12, 31), 3);
    let written = recurs.config_over(&client);
    assert_eq!(Recurs::of(&written), Some(recurs));
    assert_eq!(written["patterns"], json!([{"type": "day", "value": -1}]));
    assert_eq!(written["endMode"], "never");
    assert_eq!(
        (&written["skipWeekend"], &written["weekendSolveMode"]),
        (&json!(true), &json!("before"))
    );
    assert_eq!(written["fromNewerClient"], "kept");
}

#[test]
fn a_moved_date_leads_back_to_the_occurrence_it_came_from() {
    use crate::unmoved;

    // 1 November 2026 is a Sunday; 1 December is a Tuesday.
    let mut config = monthly(day(2026, 1, 1), 1).config();
    config["skipWeekend"] = json!(true);
    let after = When::Recurs(config.clone());
    assert_eq!(unmoved(&after, day(2026, 11, 2)), day(2026, 11, 1));
    config["weekendSolveMode"] = json!("before");
    let before = When::Recurs(config);
    assert_eq!(unmoved(&before, day(2026, 10, 30)), day(2026, 11, 1));
    assert_eq!(unmoved(&before, day(2026, 12, 1)), day(2026, 12, 1));
    assert_eq!(unmoved(&before, day(2026, 12, 9)), day(2026, 12, 9));
}

#[test]
fn editing_schedule_match_preserves_other_predicates_options_and_order() {
    let raw = serde_json::json!([
        {"field":"notes","op":"contains","value":"bill","options":{"extra":true}},
        {"field":"description","op":"is","value":"original","options":{"client":42}},
        {"field":"acct","op":"is","value":"one"},
        {"field":"amount","op":"isbetween","value":{"num1":-2500,"num2":-4500}},
        {"field":"description","op":"isnot","value":"exception"}
    ]);
    let mut terms = crate::Terms::read(&raw.to_string()).unwrap();
    terms.payee = Some("replacement".into());
    terms.account = None;
    let written: serde_json::Value =
        serde_json::from_str(&terms.write_edits(&raw.to_string()).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!([raw[0],{"field":"description","op":"is","value":"replacement","options":{"client":42}},raw[3],raw[4]])
    );
}
