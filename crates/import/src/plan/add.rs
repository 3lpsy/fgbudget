use fgbudget_rules::{Slot, SplitError, Transaction, World};

use super::decision::Decision;
use crate::options::Options;
use crate::rows::Prepared;

fn amount(t: &Transaction) -> i64 {
    t.amount.value().copied().unwrap_or(0)
}

fn or_null(flag: &Slot<bool>) -> Slot<bool> {
    flag.value().map_or(Slot::Null, |value| Slot::Value(*value))
}

/// Upstream's `makeChild` for the split at `position`: what the split does not say comes from
/// the parent, and its date, account and flags always do.
fn child(
    parent: &Transaction,
    split: &Transaction,
    position: usize,
    world: &mut World,
) -> Transaction {
    let mut child = split.clone();
    if child.amount.is_absent() {
        child.amount = Slot::Value(0);
    }
    if child.category.is_absent() {
        child.category = parent.category.clone();
    }
    if child.payee.is_absent() {
        child.payee = parent.payee.clone();
    }
    if child.id.is_none() {
        child.id = Some(world.new_id());
    }
    child.account = parent.account.clone();
    child.date = parent.date.clone();
    child.cleared = or_null(&parent.cleared);
    child.reconciled = or_null(&parent.reconciled);
    child.starting_balance_flag = or_null(&parent.starting_balance_flag);
    // Splits keep their order below the parent: 0, -1, -2.
    child.sort_order = Some(0.0 - position as f64);
    child.is_child = true;
    child.parent_id = parent.id.clone();
    child.error = None;
    child
}

/// Upstream's insert of an unmatched row. `sort_index` is how many transactions the plan has
/// added so far.
pub(crate) fn decide(
    row: Prepared,
    options: &Options,
    sort_index: usize,
    world: &mut World,
) -> Decision {
    let mut t = row.transaction;
    if t.tombstone {
        return Decision::Dropped;
    }
    // Splits a rule made come before the ones the row brought.
    let mut splits = std::mem::take(&mut t.subtransactions);
    if splits.is_empty() {
        splits = row.subtransactions;
    }
    t.id = Some(world.new_id());
    if t.category.truthy().is_none() {
        t.category = Slot::Null;
    }
    if t.cleared.value().is_none() {
        t.cleared = Slot::Value(options.default_cleared);
    }
    let children: Vec<Transaction> = splits
        .iter()
        .enumerate()
        .map(|(position, split)| child(&t, split, position, world))
        .collect();
    if !children.is_empty() {
        t.is_parent = true;
        let difference = amount(&t) - children.iter().map(amount).sum::<i64>();
        t.error = (difference != 0).then_some(SplitError { difference });
    }
    Decision::Add {
        transaction: Box::new(t),
        subtransactions: children,
        imported_id: row.imported_id,
        raw_synced_data: row.raw_synced_data,
        sort_index,
    }
}
