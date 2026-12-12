use super::outcome::{SkipReason, Skipped};
use crate::compile::{Action, ActionKind, SplitMethod};
use crate::eval::js_round;
use crate::{Slot, SplitError, Transaction, World};

/// Upstream's `makeChild`: a split takes its account, date and flags from the parent.
fn make_child(
    parent: &Transaction,
    payee: Slot<String>,
    sort_order: f64,
    world: &mut World,
) -> Transaction {
    let or_null = |slot: &Slot<bool>| slot.value().map_or(Slot::Null, |v| Slot::Value(*v));
    Transaction {
        id: Some(world.new_id()),
        amount: Slot::Value(0),
        category: parent.category.clone(),
        payee,
        account: parent.account.clone(),
        date: parent.date.clone(),
        cleared: or_null(&parent.cleared),
        reconciled: or_null(&parent.reconciled),
        starting_balance_flag: or_null(&parent.starting_balance_flag),
        sort_order: Some(sort_order),
        is_child: true,
        parent_id: parent.id.clone(),
        ..Transaction::default()
    }
}

/// What the splits fall short of the parent by. Upstream's `recalculateSplit`.
fn remainder(parent: &Transaction, children: &[Transaction]) -> i64 {
    parent.amount_or_zero()
        - children
            .iter()
            .map(Transaction::amount_or_zero)
            .sum::<i64>()
}

fn add(child: &mut Transaction, amount: i64) {
    child.amount = Slot::Value(child.amount_or_zero() + amount);
}

/// Upstream's `execSplitActions`. `actions` are `(position in the rule, action)` for the
/// actions with a split index; the transaction already has the others applied.
pub(crate) fn exec_split(
    actions: &[(usize, &Action)],
    mut parent: Transaction,
    world: &mut World,
    rule_id: &str,
    skipped: &mut Vec<Skipped>,
) -> Option<Transaction> {
    let mut children = std::mem::take(&mut parent.subtransactions);
    if !parent.is_parent {
        // The first child stands in for "apply to all" and is dropped at the end.
        let order = parent
            .sort_order
            .filter(|order| *order != 0.0)
            .unwrap_or(-1.0);
        children = vec![make_child(&parent, parent.payee.clone(), order, world)];
        parent.is_parent = true;
        parent.payee = Slot::Null;
    }

    let mut skip = |action: usize, reason| {
        skipped.push(Skipped {
            rule_id: rule_id.to_owned(),
            action,
            reason,
        });
    };
    for (position, action) in actions {
        let index = action.split_index as usize;
        if index >= children.len() {
            let last = children.last();
            let payee = last
                .and_then(|c| c.payee.value())
                .map_or(parent.payee.clone(), |p| Slot::Value(p.clone()));
            let order = last.and_then(|c| c.sort_order).unwrap_or(0.0) - 1.0;
            let child = make_child(&parent, payee, order, world);
            children.push(child);
        }
        // Upstream adds one split per action, so an index further out is a crash there.
        let child = children.get_mut(index)?;
        if let Err(reason) = action.exec(child, world) {
            skip(*position, reason);
        }
    }

    let method = |wanted: SplitMethod| {
        actions.iter().filter(move |(_, action)| {
            matches!(&action.kind, ActionKind::SetSplitAmount { method, .. } if *method == wanted)
        })
    };
    // Percentages are of what the fixed amounts left, all taken from the same remainder.
    let after_fixed = remainder(&parent, &children);
    for (position, action) in method(SplitMethod::FixedPercent) {
        let ActionKind::SetSplitAmount { value, .. } = &action.kind else {
            continue;
        };
        match value.as_f64() {
            Some(percent) => {
                // Upstream's arithmetic is in doubles, so this is too, to round the same way.
                let amount = js_round(after_fixed as f64 * (percent / 100.0)) as i64;
                children[action.split_index as usize].amount = Slot::Value(amount);
            }
            None => skip(*position, SkipReason::ValueType),
        }
    }
    // The rest is shared evenly, and the last such split absorbs the rounding.
    let after_percent = remainder(&parent, &children);
    let shares: Vec<usize> = method(SplitMethod::Remainder)
        .map(|(_, action)| action.split_index as usize)
        .collect();
    if let Some(last) = shares.iter().max() {
        let share = js_round(after_percent as f64 / shares.len() as f64) as i64;
        for index in &shares {
            children[*index].amount = Slot::Value(share);
        }
        let leftover = remainder(&parent, &children);
        add(&mut children[*last], leftover);
    }

    children.remove(0);
    let difference = remainder(&parent, &children);
    parent.error = (difference != 0).then_some(SplitError { difference });
    parent.subtransactions = children;
    Some(parent)
}
