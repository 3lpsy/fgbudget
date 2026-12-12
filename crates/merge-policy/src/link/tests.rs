use std::collections::{HashMap, HashSet};

use fgbudget_changes::StoredTransaction;

use super::{link, unlink};
use crate::support::{bank, leg, split, transfer};
use crate::{Leg, Limits, Refusal, SNAPSHOT_VERSION, Snapshot};

const PAYEES: (&str, &str) = ("payee-of-checking", "payee-of-card");

/// The card's side of a payment: money in, as the card's bank reported it.
fn card(id: &str, amount: i64, date: i64) -> StoredTransaction {
    StoredTransaction {
        account: Some("card".to_owned()),
        imported_payee: Some("PAYMENT THANK YOU".to_owned()),
        ..bank(id, amount, date)
    }
}

fn paid() -> (Leg, Leg) {
    let out = StoredTransaction {
        payee: Some("payee-autopay".to_owned()),
        category: Some("cat-bills".to_owned()),
        notes: Some("statement".to_owned()),
        ..bank("out", -42_000, 20_260_303)
    };
    (leg(out), leg(card("in", 42_000, 20_260_304)))
}

fn linked(
    first: &Leg,
    second: &Leg,
    offbudget: &[&str],
) -> Result<Vec<StoredTransaction>, Refusal> {
    let offbudget: HashSet<String> = offbudget.iter().map(|id| (*id).to_owned()).collect();
    link(first, second, PAYEES, &offbudget, &Limits::default())
}

#[test]
fn link_makes_two_halves_that_keep_their_own_bank_facts() {
    let (out, back) = paid();
    let rows = linked(&out, &back, &[]).unwrap();
    assert_eq!(rows.len(), 2);
    let (first, second) = (&rows[0], &rows[1]);
    assert_eq!((first.id.as_str(), second.id.as_str()), ("out", "in"));
    assert_eq!(first.transfer_id.as_deref(), Some("in"));
    assert_eq!(second.transfer_id.as_deref(), Some("out"));
    // Each takes the payee that stands for the other's account.
    assert_eq!(first.payee.as_deref(), Some("payee-of-card"));
    assert_eq!(second.payee.as_deref(), Some("payee-of-checking"));
    // Both accounts are on budget: neither keeps a category.
    assert_eq!((&first.category, &second.category), (&None, &None));
    for (after, before) in [(first, &out.row), (second, &back.row)] {
        assert_eq!(after.imported_id, before.imported_id);
        assert_eq!(after.imported_payee, before.imported_payee);
        assert_eq!((after.amount, after.date), (before.amount, before.date));
        assert_eq!(
            (after.cleared, &after.notes),
            (before.cleared, &before.notes)
        );
        assert!(!after.tombstone);
    }
}

#[test]
fn link_keeps_the_category_when_exactly_one_account_is_off_budget() {
    let (out, back) = paid();
    let rows = linked(&out, &back, &["card"]).unwrap();
    assert_eq!(rows[0].category.as_deref(), Some("cat-bills"));
    assert_eq!(rows[1].category, None);
    let rows = linked(&out, &back, &["card", "checking"]).unwrap();
    assert_eq!(rows[0].category, None, "two off-budget accounts keep none");
}

#[test]
fn link_refuses_what_is_not_two_plain_rows_of_two_accounts() {
    let (out, back) = paid();
    let with = |change: fn(&mut StoredTransaction)| {
        let mut other = back.clone();
        change(&mut other.row);
        linked(&out, &other, &[])
    };
    assert_eq!(linked(&out, &out, &[]), Err(Refusal::SameRow));
    assert_eq!(with(|row| row.is_parent = true), Err(Refusal::LinkSplit));
    assert_eq!(with(|row| row.is_child = true), Err(Refusal::LinkSplit));
    let parted = split(back.row.clone(), &[20_000, 22_000]);
    assert_eq!(linked(&out, &parted, &[]), Err(Refusal::LinkSplit));
    assert_eq!(
        with(|row| row.starting_balance_flag = true),
        Err(Refusal::LinkStartingBalance)
    );
    assert_eq!(
        with(|row| row.transfer_id = Some("elsewhere".to_owned())),
        Err(Refusal::LinkTransfer)
    );
    let moved = transfer("t", -42_000, 20_260_303, "savings");
    assert_eq!(linked(&moved, &back, &[]), Err(Refusal::LinkTransfer));
    assert_eq!(with(|row| row.reconciled = true), Err(Refusal::Reconciled));
    assert!(Refusal::Reconciled.is_conflict());
    assert_eq!(
        with(|row| row.account = Some("checking".to_owned())),
        Err(Refusal::LinkSameAccount)
    );
    assert_eq!(
        with(|row| row.amount = -42_000),
        Err(Refusal::LinkSameSigns)
    );
    assert_eq!(with(|row| row.amount = 0), Err(Refusal::LinkSameSigns));
    // 20 percent of the larger amount is the default tolerance, 5 days the window.
    assert!(with(|row| row.amount = 52_500).is_ok());
    assert_eq!(with(|row| row.amount = 52_600), Err(Refusal::LinkAmount));
    assert!(with(|row| row.date = Some(20_260_308)).is_ok());
    assert_eq!(
        with(|row| row.date = Some(20_260_309)),
        Err(Refusal::LinkDate)
    );
    for refusal in [
        Refusal::LinkSplit,
        Refusal::LinkAmount,
        Refusal::LinkSameAccount,
    ] {
        assert!(!refusal.is_conflict(), "{refusal} is the request's fault");
    }
}

/// A link as the service records it, and the budget's rows right after it.
fn recorded() -> (Snapshot, HashMap<String, StoredTransaction>) {
    let (out, back) = paid();
    let after = linked(&out, &back, &[]).unwrap();
    let current = after.iter().map(|row| (row.id.clone(), row.clone()));
    let current = current.collect();
    let snapshot = Snapshot {
        version: SNAPSHOT_VERSION,
        kept: out,
        absorbed: back,
        absorbed_is_virtual: false,
        after,
    };
    (snapshot, current)
}

#[test]
fn unlink_gives_both_rows_back_as_they_were() {
    let (snapshot, current) = recorded();
    let rows = unlink(&snapshot, &current).unwrap();
    assert_eq!(
        rows,
        [snapshot.kept.row.clone(), snapshot.absorbed.row.clone()]
    );
}

#[test]
fn unlink_keeps_a_field_edited_since_the_link() {
    let (snapshot, mut current) = recorded();
    let out = current.get_mut("out").unwrap();
    out.category = Some("cat-later".to_owned());
    out.notes = Some("paid in full".to_owned());
    let rows = unlink(&snapshot, &current).unwrap();
    let first = &rows[0];
    assert_eq!(first.category.as_deref(), Some("cat-later"));
    assert_eq!(first.notes.as_deref(), Some("paid in full"));
    // What the link wrote and nobody touched goes back.
    assert_eq!(first.payee.as_deref(), Some("payee-autopay"));
    assert_eq!(first.transfer_id, None);
    assert_eq!(rows[1], snapshot.absorbed.row);
}

#[test]
fn unlink_leaves_a_deleted_first_half_deleted_and_restores_the_second() {
    let (snapshot, mut current) = recorded();
    for row in current.values_mut() {
        row.tombstone = true;
    }
    let rows = unlink(&snapshot, &current).unwrap();
    assert!(rows[0].tombstone && rows[0].transfer_id.is_none());
    assert_eq!(rows[1], snapshot.absorbed.row);
}

#[test]
fn unlink_refuses_a_half_reconciled_since() {
    let (snapshot, mut current) = recorded();
    current.get_mut("in").unwrap().reconciled = true;
    assert_eq!(unlink(&snapshot, &current), Err(Refusal::Reconciled));
}
