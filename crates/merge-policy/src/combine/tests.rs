use std::collections::HashSet;

use fgbudget_changes::StoredTransaction;

use super::combine;
use crate::support::{bank, entered, leg, row, split, transfer};
use crate::{Leg, Refusal};

fn merge(kept: &Leg, absorbed: &Leg) -> Result<Vec<StoredTransaction>, Refusal> {
    let mut next = 0;
    let mut new_id = || {
        next += 1;
        format!("new-{next}")
    };
    combine(kept, absorbed, false, &HashSet::new(), &mut new_id)
}

fn by_id<'a>(rows: &'a [StoredTransaction], id: &str) -> &'a StoredTransaction {
    rows.iter().find(|row| row.id == id).unwrap()
}

#[test]
fn policy_bank_facts_win_and_the_persons_facts_win_whichever_row_is_kept() {
    let hand = entered("hand", -1200, 20_260_301);
    let from_bank = StoredTransaction {
        payee: Some("payee-bank".to_owned()),
        category: Some("cat-rule".to_owned()),
        notes: Some("POS".to_owned()),
        ..bank("b", -1250, 20_260_303)
    };
    for (kept, absorbed) in [(&from_bank, &hand), (&hand, &from_bank)] {
        let rows = merge(&leg(kept.clone()), &leg(absorbed.clone())).unwrap();
        let merged = &rows[0];
        assert_eq!(merged.id, kept.id, "the kept row keeps its id");
        // The bank's facts.
        assert_eq!((merged.amount, merged.date), (-1250, Some(20_260_303)));
        assert_eq!(merged.imported_id.as_deref(), Some("bank-b"));
        assert_eq!(merged.imported_payee.as_deref(), Some("LANTERN CAFE 0042"));
        assert!(merged.cleared);
        // The person's facts.
        assert_eq!(merged.payee.as_deref(), Some("payee-cafe"));
        assert_eq!(merged.category.as_deref(), Some("cat-dining"));
        assert_eq!(merged.notes.as_deref(), Some("with Ada"));
        let gone = by_id(&rows, &absorbed.id);
        assert!(gone.tombstone && rows.len() == 2);
    }
}

#[test]
fn policy_the_bank_fills_what_the_person_left_blank() {
    let hand = StoredTransaction {
        category: None,
        notes: Some("  ".to_owned()),
        payee: None,
        ..entered("hand", -1250, 20_260_301)
    };
    let from_bank = StoredTransaction {
        payee: Some("payee-bank".to_owned()),
        category: Some("cat-rule".to_owned()),
        notes: Some("POS".to_owned()),
        ..bank("b", -1250, 20_260_303)
    };
    let rows = merge(&leg(hand), &leg(from_bank)).unwrap();
    let merged = &rows[0];
    assert_eq!(merged.payee.as_deref(), Some("payee-bank"));
    assert_eq!(merged.category.as_deref(), Some("cat-rule"));
    assert_eq!(merged.notes.as_deref(), Some("POS"));
}

#[test]
fn policy_between_two_entered_rows_the_kept_one_wins() {
    let kept = entered("phone", -900, 20_260_301);
    let other = StoredTransaction {
        category: Some("cat-other".to_owned()),
        notes: Some("typed twice".to_owned()),
        cleared: true,
        ..entered("web", -950, 20_260_304)
    };
    let rows = merge(&leg(kept), &leg(other)).unwrap();
    let merged = &rows[0];
    assert_eq!((merged.amount, merged.date), (-900, Some(20_260_301)));
    assert_eq!(merged.category.as_deref(), Some("cat-dining"));
    assert_eq!(merged.notes.as_deref(), Some("with Ada"));
    assert!(merged.cleared, "cleared holds if either was");
    assert_eq!(merged.imported_id, None);
}

#[test]
fn policy_of_two_bank_rows_the_booked_one_is_the_bank() {
    let pending = StoredTransaction {
        cleared: false,
        category: Some("cat-dining".to_owned()),
        ..bank("pending", -1000, 20_260_301)
    };
    let booked = bank("booked", -1180, 20_260_303);
    let rows = merge(&leg(pending), &leg(booked)).unwrap();
    let merged = &rows[0];
    assert_eq!(merged.id, "pending");
    assert_eq!((merged.amount, merged.date), (-1180, Some(20_260_303)));
    assert_eq!(merged.imported_id.as_deref(), Some("bank-booked"));
    assert_eq!(merged.category.as_deref(), Some("cat-dining"));
}

#[test]
fn refusals_name_what_is_not_one_transaction() {
    let a = leg(entered("a", -500, 20_260_301));
    let refused = |kept: &Leg, absorbed: &Leg| merge(kept, absorbed).unwrap_err();
    assert_eq!(refused(&a, &a), Refusal::SameRow);
    let income = leg(bank("in", 500, 20_260_301));
    assert_eq!(refused(&a, &income), Refusal::OppositeSigns);
    let mut elsewhere = leg(bank("b", -500, 20_260_301));
    elsewhere.row.account = Some("savings".to_owned());
    assert_eq!(refused(&a, &elsewhere), Refusal::DifferentAccounts);
    let mut part = leg(bank("p", -500, 20_260_301));
    part.row.is_child = true;
    assert_eq!(refused(&a, &part), Refusal::Part);
    let mut opening = leg(bank("o", -500, 20_260_301));
    opening.row.starting_balance_flag = true;
    assert_eq!(refused(&opening, &a), Refusal::StartingBalance);
}

#[test]
fn reconciled_rows_are_never_merged_on_either_side_or_through_a_transfer() {
    let a = leg(entered("a", -500, 20_260_301));
    let mut locked = leg(bank("b", -500, 20_260_301));
    locked.row.reconciled = true;
    assert_eq!(merge(&a, &locked).unwrap_err(), Refusal::Reconciled);
    assert_eq!(merge(&locked, &a).unwrap_err(), Refusal::Reconciled);
    let mut moved = transfer("t", -500, 20_260_301, "savings");
    moved.other_half.as_mut().unwrap().reconciled = true;
    let plain = leg(bank("b2", -500, 20_260_301));
    assert_eq!(merge(&plain, &moved).unwrap_err(), Refusal::Reconciled);
    assert!(Refusal::Reconciled.is_conflict());
}

#[test]
fn transfer_entered_by_hand_absorbed_into_the_bank_row_keeps_its_other_half() {
    let from_bank = leg(bank("b", -5000, 20_260_303));
    let moved = transfer("t", -5000, 20_260_301, "savings");
    let rows = merge(&from_bank, &moved).unwrap();
    let merged = &rows[0];
    assert_eq!(merged.payee.as_deref(), Some("payee-of-savings"));
    assert_eq!(merged.transfer_id.as_deref(), Some("t-half"));
    assert_eq!(merged.category, None);
    let half = by_id(&rows, "t-half");
    assert_eq!(half.transfer_id.as_deref(), Some("b"));
    assert_eq!((half.amount, half.tombstone), (5000, false));
    let gone = by_id(&rows, "t");
    assert!(gone.tombstone && gone.transfer_id.is_none());
}

#[test]
fn transfer_kept_takes_the_bank_amount_on_both_halves() {
    let moved = transfer("t", -5000, 20_260_301, "savings");
    let from_bank = leg(bank("b", -5100, 20_260_303));
    let rows = merge(&moved, &from_bank).unwrap();
    assert_eq!(rows[0].amount, -5100);
    assert_eq!(rows[0].transfer_id.as_deref(), Some("t-half"));
    assert_eq!(by_id(&rows, "t-half").amount, 5100);
    assert!(by_id(&rows, "b").tombstone);
}

#[test]
fn transfer_to_an_off_budget_account_keeps_its_category() {
    let off: HashSet<String> = ["brokerage".to_owned()].into();
    let mut moved = transfer("t", -5000, 20_260_301, "brokerage");
    moved.row.category = Some("cat-invest".to_owned());
    let from_bank = leg(bank("b", -5000, 20_260_303));
    let mut new_id = || "n".to_owned();
    let rows = combine(&from_bank, &moved, false, &off, &mut new_id).unwrap();
    assert_eq!(rows[0].category.as_deref(), Some("cat-invest"));
}

#[test]
fn two_transfers_merge_both_halves_and_only_into_the_same_account() {
    let kept = transfer("t", -5000, 20_260_301, "savings");
    let mut twice = transfer("u", -5000, 20_260_302, "savings");
    let other_half = twice.other_half.as_mut().unwrap();
    other_half.imported_id = Some("bank-savings".to_owned());
    other_half.cleared = true;
    let rows = merge(&kept, &twice).unwrap();
    let half = by_id(&rows, "t-half");
    assert_eq!(half.imported_id.as_deref(), Some("bank-savings"));
    assert!(half.cleared && half.amount == 5000);
    assert_eq!(half.date, Some(20_260_302), "the bank's date, on its half");
    assert!(by_id(&rows, "u").tombstone && by_id(&rows, "u-half").tombstone);
    let elsewhere = transfer("v", -5000, 20_260_302, "brokerage");
    assert_eq!(
        merge(&kept, &elsewhere).unwrap_err(),
        Refusal::DifferentTransfers
    );
}

#[test]
fn split_entered_by_hand_moves_to_the_bank_row_as_new_parts() {
    let from_bank = leg(bank("b", -3000, 20_260_303));
    let parted = split(entered("hand", -3000, 20_260_301), &[-1000, -2000]);
    let rows = merge(&from_bank, &parted).unwrap();
    let merged = &rows[0];
    assert!(merged.is_parent && merged.category.is_none());
    let new: Vec<_> = rows
        .iter()
        .filter(|row| row.id.starts_with("new-"))
        .collect();
    assert_eq!(new.len(), 2);
    for part in &new {
        assert_eq!(part.parent_id.as_deref(), Some("b"));
        assert!(part.is_child && part.cleared && part.date == Some(20_260_303));
        assert_eq!(part.payee.as_deref(), Some("payee-cafe"));
    }
    assert_eq!(new.iter().map(|part| part.amount).sum::<i64>(), -3000);
    assert_eq!(new[0].category.as_deref(), Some("cat-0"));
    let gone = rows.iter().filter(|row| row.tombstone).count();
    assert_eq!(gone, 3, "the entered split and its two parts");
}

#[test]
fn split_that_does_not_add_up_to_the_bank_amount_is_refused() {
    let from_bank = leg(bank("b", -3100, 20_260_303));
    let parted = split(entered("hand", -3000, 20_260_301), &[-1000, -2000]);
    assert_eq!(
        merge(&from_bank, &parted).unwrap_err(),
        Refusal::SplitAmount
    );
    assert_eq!(
        merge(&parted, &from_bank).unwrap_err(),
        Refusal::SplitAmount
    );
    assert!(Refusal::SplitAmount.is_conflict());
}

#[test]
fn split_kept_keeps_its_parts_which_follow_the_bank_date() {
    let parted = split(entered("hand", -3000, 20_260_301), &[-1000, -2000]);
    let from_bank = leg(bank("b", -3000, 20_260_303));
    let rows = merge(&parted, &from_bank).unwrap();
    assert!(rows[0].is_parent);
    let part = by_id(&rows, "hand-part-0");
    assert_eq!((part.date, part.cleared), (Some(20_260_303), true));
    let moved = transfer("t", -3000, 20_260_301, "savings");
    assert_eq!(merge(&parted, &moved).unwrap_err(), Refusal::SplitTransfer);
}

#[test]
fn an_incoming_bank_row_is_merged_without_a_row_of_its_own() {
    let hand = leg(entered("hand", -1250, 20_260_301));
    let incoming = leg(bank("virtual", -1250, 20_260_302));
    let mut new_id = || "n".to_owned();
    let rows = combine(&hand, &incoming, true, &HashSet::new(), &mut new_id).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].imported_id.as_deref(), Some("bank-virtual"));
    assert_eq!(row("x", 1, 1).imported_id, None);
}
