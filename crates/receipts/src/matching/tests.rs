//! Ranking against invented receipts and bank lines.

use chrono::NaiveDate;

use crate::extract::Receipt;
use crate::matching::{
    AmountMatch, Candidate, MatchSettings, MatchSettingsError, Ranked, clearly_best, rank,
    similarity,
};

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, day).unwrap()
}

fn receipt(total_minor: i64, tip_minor: Option<i64>) -> Receipt {
    Receipt {
        merchant: "Pelican Grocery".to_owned(),
        purchased_on: Some(day(9)),
        currency: "USD".to_owned(),
        total_minor,
        tax_minor: None,
        tip_minor,
        payment_last4: None,
        order_id: None,
        lines: Vec::new(),
    }
}

fn bank(id: &str, date: u32, amount_minor: i64, payee: &str) -> Candidate {
    Candidate {
        id: id.to_owned(),
        date: day(date),
        amount_minor,
        payee: payee.to_owned(),
        imported_payee: String::new(),
    }
}

// A receipt from a merchant no payee below is named for, and whether one candidate wins.
fn pick(candidates: &[Candidate]) -> Option<String> {
    let mut receipt = receipt(540, None);
    receipt.merchant = "Northwind.com".to_owned();
    receipt.purchased_on = Some(day(12));
    let ranked = rank(&receipt, candidates, &MatchSettings::new(7, 30).unwrap());
    clearly_best(&ranked).map(|best| best.id.clone())
}

fn ids(ranked: &[Ranked]) -> Vec<&str> {
    ranked.iter().map(|ranked| ranked.id.as_str()).collect()
}

#[test]
fn an_exact_amount_ranks_before_one_within_the_tip_tolerance() {
    let candidates = [
        bank("tipped", 9, -5_000, "PELICAN GROCERY"),
        bank("exact", 11, -4_217, "CARD PURCHASE 0042"),
        bank("too-much", 9, -6_000, "PELICAN GROCERY"),
        bank("less", 9, -4_000, "PELICAN GROCERY"),
    ];
    let ranked = rank(
        &receipt(4_217, None),
        &candidates,
        &MatchSettings::default(),
    );
    assert_eq!(ids(&ranked), ["exact", "tipped"]);
    assert_eq!(ranked[0].amount, AmountMatch::Exact);
    assert_eq!(ranked[0].days_apart, Some(2));
    assert_eq!(
        ranked[1].amount,
        AmountMatch::WithinTip { extra_minor: 783 }
    );
    assert_eq!(ranked[1].payee_similarity, 100);
}

#[test]
fn a_receipt_that_shows_its_tip_matches_only_exactly() {
    let candidates = [bank("more", 9, -5_000, "PELICAN GROCERY")];
    let settings = MatchSettings::default();
    assert!(rank(&receipt(4_217, Some(600)), &candidates, &settings).is_empty());
    assert_eq!(
        rank(&receipt(4_217, Some(0)), &candidates, &settings).len(),
        1
    );
    let no_tips = MatchSettings::new(5, 0).unwrap();
    assert!(rank(&receipt(4_217, None), &candidates, &no_tips).is_empty());
}

#[test]
fn only_dates_inside_the_window_are_offered() {
    let candidates = [
        bank("before", 3, -4_217, "PELICAN GROCERY"),
        bank("edge", 14, -4_217, "PELICAN GROCERY"),
        bank("after", 15, -4_217, "PELICAN GROCERY"),
        bank("early", 4, -4_217, "PELICAN GROCERY"),
    ];
    let ranked = rank(
        &receipt(4_217, None),
        &candidates,
        &MatchSettings::default(),
    );
    // Equal on amount and payee, so the id settles the order of two equally distant days.
    assert_eq!(ids(&ranked), ["early", "edge"]);
    assert_eq!(ranked[0].days_apart, Some(-5));

    let mut undated = receipt(4_217, None);
    undated.purchased_on = None;
    let ranked = rank(&undated, &candidates, &MatchSettings::default());
    assert_eq!(ranked.len(), 4);
    assert_eq!(ranked[0].days_apart, None);
}

#[test]
fn the_payee_breaks_a_tie_before_the_date_does() {
    let candidates = [
        bank("same-day-stranger", 9, -4_217, "HARBOR HARDWARE 221"),
        bank("later-namesake", 12, -4_217, "POS 4417 PELICAN GROC #12"),
    ];
    let ranked = rank(
        &receipt(4_217, None),
        &candidates,
        &MatchSettings::default(),
    );
    assert_eq!(ids(&ranked), ["later-namesake", "same-day-stranger"]);
    assert_eq!(ranked[0].payee_similarity, 100);
    assert!(ranked[1].payee_similarity < 40);
}

#[test]
fn money_must_move_the_way_the_receipt_says() {
    let candidates = [
        bank("deposit", 9, 4_217, "PELICAN GROCERY"),
        bank("purchase", 9, -4_217, "PELICAN GROCERY"),
    ];
    let settings = MatchSettings::default();
    assert_eq!(
        ids(&rank(&receipt(4_217, None), &candidates, &settings)),
        ["purchase"]
    );
    // A refund comes back in, and no tip explains a larger one.
    assert_eq!(
        ids(&rank(&receipt(-4_217, None), &candidates, &settings)),
        ["deposit"]
    );
    let larger = [bank("larger", 9, 5_000, "PELICAN GROCERY")];
    assert!(rank(&receipt(-4_217, None), &larger, &settings).is_empty());
    assert!(rank(&receipt(0, None), &candidates, &settings).is_empty());
}

#[test]
fn similarity_ignores_case_numbers_and_bank_shorthand() {
    assert_eq!(
        similarity("Pelican Grocery", "POS 4417 PELICAN GROC #12"),
        100
    );
    assert_eq!(similarity("Lantern Coffee", "lantern coffee"), 100);
    assert_eq!(similarity("Lantern Coffee Co.", "SQ *LANTERN COF"), 72);
    assert!(similarity("Lantern Coffee", "HARBOR HARDWARE") < 40);
    // Stray shared letter pairs are no likeness; a real one above the floor keeps its score.
    assert_eq!(similarity("Northwind.com", "Harbor Market"), 0);
    assert_eq!(similarity("Pelican Grocery", "Canal Diner"), 0);
    assert_eq!(similarity("Pelican Grocery", "Pelican Market"), 50);
    assert_eq!(similarity("", "PELICAN"), 0);
    assert_eq!(similarity("Pelican", "4417 #12"), 0);
}

#[test]
fn the_nearer_date_wins_when_no_payee_resembles_the_merchant() {
    let candidates = [
        bank("market-a", 5, -540, "Harbor Market"),
        bank("market-b", 6, -540, "Harbor Market"),
        bank("video", 13, -540, "Brook Video"),
    ];
    let mut receipt = receipt(540, None);
    receipt.merchant = "Northwind.com".to_owned();
    receipt.purchased_on = Some(day(12));
    let ranked = rank(&receipt, &candidates, &MatchSettings::new(7, 30).unwrap());
    assert_eq!(ids(&ranked), ["video", "market-b", "market-a"]);
    assert!(ranked.iter().all(|ranked| ranked.payee_similarity == 0));
    assert_eq!(pick(&candidates).as_deref(), Some("video"));
}

#[test]
fn dates_too_close_to_tell_apart_stay_a_tie() {
    let near = |id: &str, date: u32| bank(id, date, -540, "Harbor Market");
    assert_eq!(pick(&[near("a", 11), near("b", 13)]), None, "equally far");
    assert_eq!(pick(&[near("a", 12), near("b", 13)]), None, "a day apart");
    assert_eq!(pick(&[near("a", 13), near("b", 16)]), None, "three days");
    assert_eq!(
        pick(&[near("a", 9), near("b", 5)]),
        None,
        "the nearer is not near"
    );
    assert_eq!(pick(&[near("a", 13), near("b", 17)]).as_deref(), Some("a"));
    // Two near ones tie however far a third is.
    assert_eq!(pick(&[near("a", 13), near("b", 12), near("c", 5)]), None);
}

#[test]
fn the_date_decides_nothing_where_a_payee_or_the_amount_speaks() {
    // Both resemble the merchant equally: the date is no reason to choose.
    let named = |id: &str, date: u32| bank(id, date, -540, "NORTHWIND 0042");
    assert_eq!(pick(&[named("a", 12), named("b", 18)]), None);
    // One resembles it: the payee decides, as before, against the nearer date.
    let chosen = pick(&[bank("near", 12, -540, "Harbor Market"), named("far", 18)]);
    assert_eq!(chosen.as_deref(), Some("far"));
    // Amounts within the tip tolerance are never chosen between by date.
    let tipped = |id: &str, date: u32| bank(id, date, -600, "Harbor Market");
    assert_eq!(pick(&[tipped("a", 12), tipped("b", 18)]), None);
}

#[test]
fn the_bank_text_counts_when_the_payee_name_hides_the_merchant() {
    let mut renamed = bank("renamed", 13, -540, "Brook Video");
    renamed.imported_payee = "NORTHWIND BROOK VIDEO".to_owned();
    let candidates = [
        bank("market-a", 12, -540, "Harbor Market"),
        bank("market-b", 12, -540, "Harbor Market"),
        renamed,
    ];
    assert_eq!(pick(&candidates).as_deref(), Some("renamed"));
    // The better of the two texts is the score, whichever it is.
    let mut named = bank("named", 12, -540, "Northwind");
    named.imported_payee = "CARD PURCHASE 0042".to_owned();
    let mut receipt = receipt(540, None);
    receipt.merchant = "Northwind.com".to_owned();
    let ranked = rank(&receipt, &[named], &MatchSettings::default());
    assert_eq!(ranked[0].payee_similarity, 84);
}

#[test]
fn settings_have_bounds() {
    assert_eq!(
        MatchSettings::new(61, 30),
        Err(MatchSettingsError::WindowDays)
    );
    assert_eq!(
        MatchSettings::new(5, 101),
        Err(MatchSettingsError::TipPercent)
    );
    assert_eq!(MatchSettings::new(5, 30), Ok(MatchSettings::default()));
}
