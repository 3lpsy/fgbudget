//! Entries, ties and rules on invented order lines and transactions.

use chrono::NaiveDate;
use fgbudget_reference::{JobRule, NumericDates};

use crate::{Candidate, JobError, clean_rules, entries, rule_category, tie};

fn day(text: &str) -> NaiveDate {
    text.parse().expect("a day")
}

fn candidate(id: &str, date: &str, amount_minor: i64, payee: &str, notes: &str) -> Candidate {
    Candidate {
        id: id.to_owned(),
        date: day(date),
        amount_minor,
        payee: payee.to_owned(),
        category_id: None,
        searchable: notes.to_uppercase(),
    }
}

const ORDERS: &str = "Order history\n\
    2026-11-02, Order # 112-4455, Atlas hardcover, 18.40\n\
    November 4, 2026  Garden hose  $7.25\n\
    2026-11-05 two of the same 3.10\n\
    2026-11-05 two of the same 3.10\n\
    no day here 9.99\n\
    2026-11-06 refund 4.00\n\
    2026-11-30 nothing near 55.00";

#[test]
fn entries_need_a_day_and_an_amount_and_keep_an_order_number() {
    let found = entries(ORDERS, NumericDates::from_actual("yyyy-MM-dd"));
    assert_eq!(found.len(), 6);
    assert_eq!(found[0].date, day("2026-11-02"));
    assert_eq!(found[0].amount_minor, 1_840);
    assert_eq!(found[0].order.as_deref(), Some("112-4455"));
    assert_eq!(
        (found[1].date, found[1].amount_minor),
        (day("2026-11-04"), 725)
    );
    assert_eq!(found[1].order, None);
    assert!(
        entries(
            "Order placed today\n2026-11-02 no amount",
            NumericDates::from_actual("yyyy-MM-dd")
        )
        .is_empty()
    );
}

#[test]
fn numeric_entries_follow_the_budget_date_format() {
    let list = "03/09/2026, $12.02";
    let cases = [("MM/dd/yyyy", "2026-03-09"), ("dd/MM/yyyy", "2026-09-03")];
    for (format, expected) in cases {
        let rows = entries(list, NumericDates::from_actual(format));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, day(expected));
    }
    assert!(entries(list, NumericDates::from_actual("dd.MM.yyyy")).is_empty());
}

#[test]
fn ties_take_an_order_number_first_then_one_clear_amount_in_the_window() {
    let found = entries(ORDERS, NumericDates::from_actual("yyyy-MM-dd"));
    let candidates = [
        candidate(
            "by-order",
            "2026-11-09",
            -1_840,
            "Harbor Books",
            "order 112-4455",
        ),
        candidate("same-amount", "2026-11-02", -1_840, "Harbor Books", ""),
        candidate("hose", "2026-11-05", -725, "Corner Garden", ""),
        candidate("twin-a", "2026-11-05", -310, "Corner Shop", ""),
        candidate("twin-b", "2026-11-05", -310, "Corner Shop", ""),
        candidate("refund", "2026-11-07", 400, "Harbor Books", ""),
        candidate("far", "2026-10-01", -5_500, "Elsewhere", ""),
    ];
    let tied = tie(&found, &candidates, 7);
    let ids: Vec<(&str, &str)> = tied
        .ties
        .iter()
        .map(|&(entry, index)| (found[entry].line.as_str(), candidates[index].id.as_str()))
        .collect();
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert_eq!(
        ids[0].1, "by-order",
        "the order number wins over the nearer day"
    );
    assert_eq!(ids[1].1, "hose");
    assert_eq!(
        ids[2].1, "refund",
        "amounts tie whichever way the money went"
    );
    assert_eq!(tied.unclear, 2, "the twins are no clear tie");
    let none = tie(&found, &candidates[..1], 0);
    assert_eq!(none.ties.len(), 1);
}

#[test]
fn rules_are_cleaned_bounded_and_the_first_that_holds_decides() {
    let rule = |contains: &str, category: &str| JobRule {
        contains: contains.to_owned(),
        category_id: category.to_owned(),
    };
    let rules = clean_rules(vec![
        rule(" Garden\tHOSE ", "cat-garden"),
        rule("atlas", "cat-books"),
    ])
    .expect("clean");
    assert_eq!(rules[0].contains, "garden hose");
    assert_eq!(
        rule_category(&rules, "November 4: GARDEN HOSE 7.25"),
        Some("cat-garden")
    );
    assert_eq!(rule_category(&rules, "Atlas hardcover"), Some("cat-books"));
    assert_eq!(rule_category(&rules, "a novel"), None);
    assert!(matches!(
        clean_rules(vec![rule("x", "cat")]),
        Err(JobError::Invalid(_))
    ));
    assert!(clean_rules(vec![rule("atlas", "not an id!")]).is_err());
    assert!(clean_rules(vec![rule("atlas", "cat"); 21]).is_err());
}

#[test]
fn an_order_number_ties_only_as_a_whole_token() {
    let found = entries(
        "2026-11-02 Order 1500 desk lamp 12.99",
        NumericDates::from_actual("yyyy-MM-dd"),
    );
    assert_eq!(found[0].order.as_deref(), Some("1500"));
    // Each alone, so no second holder hides a wrong tie.
    for notes in ["TV  1500.00", "order 115004", "ref 21500"] {
        let alone = [candidate(
            "other",
            "2026-11-03",
            -150_000,
            "Big Screens",
            notes,
        )];
        assert!(tie(&found, &alone, 7).ties.is_empty(), "{notes}");
    }
    let lamp = [candidate(
        "lamp",
        "2026-11-03",
        -2_500,
        "Lamp Shop",
        "Order #1500.",
    )];
    assert_eq!(tie(&found, &lamp, 7).ties, [(0, 0)]);
}
