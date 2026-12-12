use fgbudget_changes::StoredTransaction;

use super::{
    Limits, PAYMENT_WORDS, TRANSFER_WORDS, is_transfer_payee, is_transfer_text, outside_payee,
    rank, twins,
};
use crate::support::{bank, entered};

fn ids(target: &StoredTransaction, rows: &[StoredTransaction]) -> Vec<String> {
    let found = rank(target, rows, |_, _| false, &Limits::default());
    found.into_iter().map(|candidate| candidate.id).collect()
}

#[test]
fn candidates_are_ranked_exact_and_near_first() {
    let target = bank("b", -1250, 20_260_310);
    let rows = [
        entered("same-day", -1250, 20_260_310),
        entered("tip", -1100, 20_260_309),
        entered("late", -1250, 20_260_314),
        StoredTransaction {
            cleared: false,
            ..bank("hold", -1250, 20_260_310)
        },
    ];
    let found = rank(&target, &rows, |_, _| false, &Limits::default());
    let order: Vec<&str> = found.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(order[0], "same-day");
    assert_eq!(order.len(), 4);
    assert!(found[0].score > found[3].score);
    assert_eq!((found[0].amount_off, found[0].days_apart), (0, 0));
    let tip = found.iter().find(|c| c.id == "tip").unwrap();
    assert_eq!((tip.amount_off, tip.days_apart), (150, 1));
}

#[test]
fn candidates_stop_at_the_window_and_the_tolerance() {
    let target = bank("b", -1000, 20_260_310);
    let rows = [
        entered("day-5", -1000, 20_260_315),
        entered("day-6", -1000, 20_260_316),
        entered("off-20", -800, 20_260_310),
        entered("off-21", -790, 20_260_310),
        entered("refund", 1000, 20_260_310),
    ];
    assert_eq!(ids(&target, &rows), ["day-5", "off-20"]);
    let exact = Limits {
        tolerance_percent: 0,
        window_days: 0,
    };
    let found = rank(&target, &rows, |_, _| false, &exact);
    assert!(found.is_empty());
}

#[test]
fn candidates_leave_out_what_cannot_or_must_not_be_merged() {
    let target = entered("hand", -1000, 20_260_310);
    let mut locked = bank("locked", -1000, 20_260_310);
    locked.reconciled = true;
    let mut gone = bank("gone", -1000, 20_260_310);
    gone.tombstone = true;
    let mut part = bank("part", -1000, 20_260_310);
    part.is_child = true;
    let rows = [
        locked,
        gone,
        part,
        bank("said-no", -1000, 20_260_310),
        target.clone(),
    ];
    let found = rank(
        &target,
        &rows,
        |a, b| (a, b) == ("hand", "said-no"),
        &Limits::default(),
    );
    assert!(found.is_empty());
    // Two booked bank rows are two purchases; a pending one may be the booked one's hold.
    let booked = bank("booked", -1000, 20_260_310);
    let mut hold = bank("hold", -1000, 20_260_309);
    assert!(ids(&booked, std::slice::from_ref(&hold)).is_empty());
    hold.cleared = false;
    assert_eq!(ids(&booked, &[hold]), ["hold"]);
}

#[test]
fn a_window_crosses_months_and_refuses_a_day_that_is_not_one() {
    assert_eq!(
        super::rank::window(20_260_302, 5),
        Some((20_260_225, 20_260_307))
    );
    assert_eq!(super::rank::window(20_261_340, 5), None);
}

fn card(id: &str, amount: i64, date: i64) -> StoredTransaction {
    StoredTransaction {
        account: Some("card".to_owned()),
        ..bank(id, amount, date)
    }
}

fn twin_ids(target: &StoredTransaction, rows: &[StoredTransaction]) -> Vec<String> {
    let found = twins(target, rows, |_, _| false, &Limits::default(), "");
    found.into_iter().map(|candidate| candidate.id).collect()
}

#[test]
fn twins_are_plain_rows_of_another_account_on_the_other_side_of_zero() {
    let target = bank("out", -42_000, 20_260_310);
    let rows = [
        card("in", 42_000, 20_260_311),
        card("same-sign", -42_000, 20_260_310),
        bank("same-account", 42_000, 20_260_310),
        card("day-6", 42_000, 20_260_316),
        card("off-21", 53_200, 20_260_310),
        StoredTransaction {
            reconciled: true,
            ..card("locked", 42_000, 20_260_310)
        },
        StoredTransaction {
            is_parent: true,
            ..card("split", 42_000, 20_260_310)
        },
        StoredTransaction {
            transfer_id: Some("elsewhere".to_owned()),
            ..card("moved", 42_000, 20_260_310)
        },
        StoredTransaction {
            starting_balance_flag: true,
            ..card("start", 42_000, 20_260_310)
        },
    ];
    assert_eq!(twin_ids(&target, &rows), ["in"]);
    let found = twins(&target, &rows, |_, _| false, &Limits::default(), "");
    assert_eq!((found[0].amount_off, found[0].days_apart), (0, 1));
    let said = |a: &str, b: &str| (a, b) == ("out", "in");
    assert!(twins(&target, &rows, said, &Limits::default(), "").is_empty());
    // A row that is a transfer already, or a split, has no twin.
    let moved = StoredTransaction {
        transfer_id: Some("elsewhere".to_owned()),
        ..target.clone()
    };
    assert!(twin_ids(&moved, &rows).is_empty());
}

#[test]
fn twins_score_high_only_for_one_twin_of_an_uncategorized_payment() {
    let limits = Limits::default();
    let target = bank("out", -42_000, 20_260_310);
    let one = [card("in", 42_000, 20_260_310)];
    let score = |target: &StoredTransaction, rows: &[StoredTransaction], text: &str| {
        twins(target, rows, |_, _| false, &limits, text)[0].score
    };
    assert_eq!(score(&target, &one, "CARD AUTOPAY 0042"), 100);
    assert_eq!(score(&target, &one, "Lantern Cafe"), 75);
    let filed = StoredTransaction {
        category: Some("cat-bills".to_owned()),
        ..target.clone()
    };
    assert_eq!(score(&filed, &one, "CARD AUTOPAY 0042"), 75);
    let two = [
        card("in", 42_000, 20_260_310),
        card("too", 42_000, 20_260_312),
    ];
    let found = twins(&target, &two, |_, _| false, &limits, "CARD AUTOPAY 0042");
    assert_eq!(found[0].id, "in");
    assert_eq!((found[0].score, found.len()), (75, 2));
    assert!(found[1].score < found[0].score);
}

#[test]
fn transfer_words_match_anywhere_and_without_case() {
    for text in [
        "PAYMENT THANK YOU",
        "Online Pmt 0042",
        "ACH XFER TO SAVINGS",
        "Harbor Card AutoPay",
        "Mobile transfer",
        "CARD PYMT",
        "thank you",
        "AUTO PAY HARBOR",
    ] {
        assert!(is_transfer_text(text), "{text}");
    }
    for text in ["", "Lantern Cafe", "PELICAN GROCERY 0042", "Harbor Vet"] {
        assert!(!is_transfer_text(text), "{text}");
    }
    let words = TRANSFER_WORDS.iter().chain(&PAYMENT_WORDS);
    assert!(words.into_iter().all(|word| *word == word.to_lowercase()));
}

#[test]
fn transfer_words_need_more_than_the_bare_word_payment() {
    // A payment to or from a card or an account, however the bank shortens it.
    for text in [
        "Payment to Harbor card ending in 0042",
        "KESTREL ACH PMT M1234 WEB ID: 000111",
        "MOBILE PAYMENT - THANK YOU",
        "Payment received",
        "Card payment",
        "HARBOR CARD E-PAYMENT",
        "Loan repayment",
    ] {
        assert!(is_transfer_text(text), "{text}");
    }
    // Money earned or charged is not moved, and a bill's payment names no account.
    for text in [
        "Interest Payment",
        "Payment",
        "MARSH WATER PAYMENTS PPD ID: 000222",
        "Late payment fee",
        "Wire transfer fee",
        "Dividend payment to account",
        "Foreign transaction fee",
    ] {
        assert!(!is_transfer_text(text), "{text}");
    }
}

#[test]
fn transfer_wording_about_somebody_outside_the_budget_is_a_plain_payee() {
    let own = ["Checking", "Harbor Card "];
    assert_eq!(
        outside_payee("Transfer to Quillpay", &own),
        Some("Quillpay")
    );
    assert_eq!(
        outside_payee("TRANSFER FROM  Quillpay ", &own),
        Some("Quillpay")
    );
    // A move between the budget's own accounts keeps its wording, whatever the case.
    assert_eq!(outside_payee("Transfer to checking", &own), None);
    assert_eq!(outside_payee("Transfer From HARBOR CARD", &own), None);
    // Only a bridge's own wording at the start is taken off.
    for payee in [
        "Quillpay",
        "Transfer to",
        "Transfers to Quillpay",
        "Wire transfer to Quillpay",
    ] {
        assert_eq!(outside_payee(payee, &own), None, "{payee}");
    }
    assert!(!is_transfer_payee("Transfer to Quillpay", &own));
    assert!(is_transfer_payee("Transfer to Checking", &own));
    assert!(is_transfer_payee("Harbor Card Autopay", &own));
    assert!(!is_transfer_payee("Quillpay", &own));
}
