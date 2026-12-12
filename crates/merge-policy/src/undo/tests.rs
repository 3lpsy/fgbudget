use std::collections::{HashMap, HashSet};

use fgbudget_changes::StoredTransaction;

use super::undo;
use crate::support::{bank, entered, leg, split, transfer};
use crate::{Leg, Refusal, SNAPSHOT_VERSION, Snapshot, combine};

/// A merge as the service records it, and the budget's rows right after it.
fn merged(
    kept: Leg,
    absorbed: Leg,
    is_virtual: bool,
) -> (Snapshot, HashMap<String, StoredTransaction>) {
    let mut next = 0;
    let mut new_id = || {
        next += 1;
        format!("new-{next}")
    };
    let after = combine(&kept, &absorbed, is_virtual, &HashSet::new(), &mut new_id).unwrap();
    let mut current: HashMap<String, StoredTransaction> = kept
        .rows()
        .chain(absorbed.rows().filter(|_| !is_virtual))
        .map(|row| (row.id.clone(), row.clone()))
        .collect();
    for row in &after {
        current.insert(row.id.clone(), row.clone());
    }
    let snapshot = Snapshot {
        version: SNAPSHOT_VERSION,
        kept,
        absorbed,
        absorbed_is_virtual: is_virtual,
        after,
    };
    (snapshot, current)
}

fn apply(current: &mut HashMap<String, StoredTransaction>, rows: Vec<StoredTransaction>) {
    for row in rows {
        current.insert(row.id.clone(), row);
    }
}

#[test]
fn split_apart_restores_both_rows_exactly() {
    let hand = leg(entered("hand", -1200, 20_260_301));
    let from_bank = leg(bank("b", -1250, 20_260_303));
    for (kept, absorbed) in [(hand.clone(), from_bank.clone()), (from_bank, hand)] {
        let (snapshot, mut current) = merged(kept.clone(), absorbed.clone(), false);
        let rows = undo(&snapshot, &current).unwrap();
        apply(&mut current, rows);
        assert_eq!(current[&kept.row.id], kept.row);
        assert_eq!(current[&absorbed.row.id], absorbed.row);
    }
}

#[test]
fn split_apart_keeps_a_later_edit_that_does_not_conflict() {
    let (snapshot, mut current) = merged(
        leg(bank("b", -1250, 20_260_303)),
        leg(entered("hand", -1250, 20_260_301)),
        false,
    );
    // The merge never wrote the kept row's sort order or account; a client moved it since.
    current.get_mut("b").unwrap().account = Some("joint".to_owned());
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    let kept = &current["b"];
    assert_eq!(kept.account.as_deref(), Some("joint"));
    assert_eq!(kept.category, None, "what the merge gave goes back");
    assert_eq!(kept.notes, None);
    assert_eq!(current["hand"], snapshot.absorbed.row);
}

#[test]
fn split_apart_conflict_the_later_edit_stays_on_the_kept_row() {
    let (snapshot, mut current) = merged(
        leg(bank("b", -1250, 20_260_303)),
        leg(entered("hand", -1250, 20_260_301)),
        false,
    );
    // The merge gave the kept row "cat-dining"; a person filed it elsewhere afterwards.
    current.get_mut("b").unwrap().category = Some("cat-travel".to_owned());
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert_eq!(current["b"].category.as_deref(), Some("cat-travel"));
    assert_eq!(
        current["b"].payee, None,
        "an untouched field still goes back"
    );
    assert_eq!(current["hand"].category.as_deref(), Some("cat-dining"));
    assert!(!current["hand"].tombstone);
}

#[test]
fn split_apart_gives_the_bank_identity_back_to_the_absorbed_bank_row() {
    let (snapshot, mut current) = merged(
        leg(entered("hand", -1250, 20_260_301)),
        leg(bank("b", -1250, 20_260_303)),
        false,
    );
    assert_eq!(current["hand"].imported_id.as_deref(), Some("bank-b"));
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert_eq!(current["hand"].imported_id, None);
    assert_eq!(current["b"].imported_id.as_deref(), Some("bank-b"));
}

#[test]
fn split_apart_after_the_kept_row_was_deleted_brings_the_absorbed_one_back_alone() {
    let (snapshot, mut current) = merged(
        leg(entered("hand", -1250, 20_260_301)),
        leg(bank("b", -1250, 20_260_303)),
        false,
    );
    current.get_mut("hand").unwrap().tombstone = true;
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert!(current["hand"].tombstone, "a deleted row stays deleted");
    assert_eq!(current["hand"].imported_id, None, "and blocks no bank row");
    assert_eq!(
        current["hand"].amount, -1250,
        "nothing else of it is rewritten"
    );
    assert_eq!(current["b"], snapshot.absorbed.row);
}

#[test]
fn split_apart_of_an_import_match_inserts_the_bank_row() {
    let (snapshot, mut current) = merged(
        leg(entered("hand", -1200, 20_260_301)),
        leg(bank("incoming", -1250, 20_260_303)),
        true,
    );
    assert!(!current.contains_key("incoming"));
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert_eq!(
        current["incoming"].imported_id.as_deref(),
        Some("bank-incoming")
    );
    assert_eq!(current["hand"], snapshot.kept.row);
}

#[test]
fn split_apart_returns_an_adopted_transfer_to_its_row() {
    let moved = transfer("t", -5000, 20_260_301, "savings");
    let (snapshot, mut current) = merged(leg(bank("b", -5000, 20_260_303)), moved.clone(), false);
    assert_eq!(current["t-half"].transfer_id.as_deref(), Some("b"));
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert_eq!(current["t"], moved.row);
    assert_eq!(current["t-half"], moved.other_half.unwrap());
    assert_eq!(current["b"], snapshot.kept.row);
}

#[test]
fn split_apart_of_a_kept_transfer_puts_both_halves_back() {
    let moved = transfer("t", -5000, 20_260_301, "savings");
    let (snapshot, mut current) = merged(moved.clone(), leg(bank("b", -5100, 20_260_303)), false);
    assert_eq!(current["t-half"].amount, 5100);
    let rows = undo(&snapshot, &current).unwrap();
    apply(&mut current, rows);
    assert_eq!(current["t"], moved.row);
    assert_eq!(current["t-half"].amount, 5000);
    assert!(!current["b"].tombstone);
}

#[test]
fn split_apart_takes_back_the_parts_the_merge_gave_unless_they_were_edited() {
    let parted = split(entered("hand", -3000, 20_260_301), &[-1000, -2000]);
    let (snapshot, current) = merged(leg(bank("b", -3000, 20_260_303)), parted.clone(), false);
    let mut untouched = current.clone();
    let rows = undo(&snapshot, &untouched).unwrap();
    apply(&mut untouched, rows);
    assert!(untouched["new-1"].tombstone && untouched["new-2"].tombstone);
    assert_eq!(untouched["b"], snapshot.kept.row);
    assert!(!untouched["hand-part-0"].tombstone && !untouched["hand"].tombstone);

    let mut edited = current;
    edited.get_mut("new-1").unwrap().category = Some("cat-gift".to_owned());
    let rows = undo(&snapshot, &edited).unwrap();
    apply(&mut edited, rows);
    assert!(edited["b"].is_parent && !edited["new-1"].tombstone);
    assert_eq!(edited["new-1"].category.as_deref(), Some("cat-gift"));
    assert_eq!(
        edited["hand"], parted.row,
        "the absorbed split is back all the same"
    );
}

#[test]
fn split_apart_is_refused_while_a_reconciliation_locks_the_kept_row() {
    let (snapshot, mut current) = merged(
        leg(bank("b", -1250, 20_260_303)),
        leg(entered("hand", -1250, 20_260_301)),
        false,
    );
    current.get_mut("b").unwrap().reconciled = true;
    assert_eq!(undo(&snapshot, &current).unwrap_err(), Refusal::Reconciled);
}
