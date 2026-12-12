use serde_json::Value;

use chrono::NaiveDate;

use super::held::{find, is_alike};
use super::order::sort_by_distance;
use crate::options::HeldMatch;
use crate::rows::Existing;

const VECTORS: &str = include_str!("../../../../tests/vectors/import.json");

#[test]
fn ties_come_out_in_v8_order() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let cases = vectors["machine"]["sorts"].as_array().unwrap();
    assert_eq!(cases.len(), 59);
    for case in cases {
        let distances: Vec<u64> = serde_json::from_value(case["distances"].clone()).unwrap();
        let wanted: Vec<usize> = serde_json::from_value(case["order"].clone()).unwrap();
        let mut items: Vec<(u64, usize)> = distances.iter().copied().zip(0..).collect();
        sort_by_distance(&mut items);
        let order: Vec<usize> = items.into_iter().map(|(_, index)| index).collect();
        assert_eq!(order, wanted, "{distances:?}");
    }
}

const TIP: HeldMatch = HeldMatch {
    tolerance_bps: 2500,
    days: 10,
};

fn hold(amount: i64, date: &str, text: &str) -> Existing {
    Existing {
        id: format!("hold-{amount}-{date}"),
        date: date.to_owned(),
        amount,
        imported_id: Some("P-1".to_owned()),
        imported_payee: Some(text.to_owned()),
        held: true,
        ..Existing::default()
    }
}

fn settled(existing: &[Existing], amount: i64, date: &str, text: &str) -> Option<usize> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    find(&TIP, existing, |_| false, (date, amount), Some(text))
}

#[test]
fn held_texts_are_alike_when_half_the_shorter_ones_words_are_shared() {
    assert!(is_alike(
        Some("HARBOR DINER"),
        Some("Harbor Diner #204 Bayview")
    ));
    assert!(is_alike(
        Some("Pending Lantern Coffee"),
        Some("LANTERN COFFEE")
    ));
    assert!(!is_alike(Some("HARBOR DINER"), Some("PELICAN GROCERY")));
    assert!(!is_alike(Some("1234 5678"), Some("1234 5678")));
    assert!(!is_alike(None, Some("HARBOR DINER")));
}

#[test]
fn held_a_booking_settles_the_hold_it_resembles_within_the_tolerance() {
    let existing = [hold(-4000, "2026-03-05", "HARBOR DINER")];
    // With the tip, a day later, under the same name.
    assert_eq!(
        settled(&existing, -4800, "2026-03-06", "Harbor Diner 204"),
        Some(0)
    );
    // Too far in amount, in days, or on the other side of zero.
    assert_eq!(
        settled(&existing, -9000, "2026-03-06", "Harbor Diner"),
        None
    );
    assert_eq!(
        settled(&existing, -4800, "2026-03-20", "Harbor Diner"),
        None
    );
    assert_eq!(settled(&existing, 4000, "2026-03-06", "Harbor Diner"), None);
    // Another place settles it only at the very amount.
    assert_eq!(
        settled(&existing, -4800, "2026-03-06", "Pelican Grocery"),
        None
    );
    assert_eq!(
        settled(&existing, -4000, "2026-03-06", "Pelican Grocery"),
        Some(0)
    );
}

#[test]
fn held_only_an_unsettled_hold_no_one_claimed_or_cleared_is_taken() {
    let mut entered = hold(-4000, "2026-03-05", "HARBOR DINER");
    entered.held = false;
    let mut cleared = hold(-4000, "2026-03-05", "HARBOR DINER");
    cleared.cleared = true;
    let mut deleted = hold(-4000, "2026-03-05", "HARBOR DINER");
    (deleted.tombstone, deleted.held) = (true, false);
    // Retired by the caller as dropped: still a hold, behind any live one.
    let mut retired = hold(-4000, "2026-03-05", "HARBOR DINER");
    retired.tombstone = true;
    let live = hold(-4100, "2026-03-04", "HARBOR DINER");
    let existing = [entered, cleared, deleted, retired, live];
    assert_eq!(
        settled(&existing, -4000, "2026-03-06", "Harbor Diner"),
        Some(4)
    );
    let date = NaiveDate::from_ymd_opt(2026, 3, 6).unwrap();
    let text = Some("Harbor Diner");
    let without = find(&TIP, &existing, |index| index == 4, (date, -4000), text);
    assert_eq!(without, Some(3));
    let neither = find(&TIP, &existing, |index| index >= 3, (date, -4000), text);
    assert_eq!(neither, None);
}

#[test]
fn held_the_alike_hold_wins_over_a_closer_amount_elsewhere() {
    let existing = [
        hold(-4800, "2026-03-06", "PELICAN GROCERY"),
        hold(-4000, "2026-03-05", "HARBOR DINER"),
    ];
    assert_eq!(
        settled(&existing, -4800, "2026-03-06", "Harbor Diner"),
        Some(1)
    );
}
