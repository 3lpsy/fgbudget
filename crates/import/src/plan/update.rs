use fgbudget_rules::Slot;

use super::decision::{ChildUpdate, Decision, Update};
use crate::matching::{MatchKind, truthy};
use crate::options::Options;
use crate::rows::{Existing, Prepared};

fn text(slot: &Slot<String>) -> Option<String> {
    slot.truthy().map(str::to_owned)
}

/// Upstream's update of a matched transaction: the stored payee, category and notes win when
/// they hold anything, the imported id and payee are always the incoming ones.
pub(crate) fn decide(
    row: &Prepared,
    existing: &Existing,
    kind: MatchKind,
    options: &Options,
) -> Decision {
    let id = existing.id.clone();
    if existing.reconciled {
        return Decision::Locked { id, kind };
    }
    let t = &row.transaction;
    let kept = |stored: &Option<String>, incoming: &Slot<String>| {
        truthy(stored).map(str::to_owned).or_else(|| text(incoming))
    };
    let amount = t.amount.value().copied().unwrap_or(0);
    // A hold the bank has booked since: its amount is the bank's final one.
    let is_settled = kind == MatchKind::Held
        || (options.settle_pending
            && kind == MatchKind::ImportedId
            && !existing.cleared
            && t.cleared.value() == Some(&true));
    let takes_amount = kind == MatchKind::Manual || is_settled;
    let fields = Update {
        imported_id: truthy(&row.imported_id).map(str::to_owned),
        payee: kept(&existing.payee, &t.payee),
        category: kept(&existing.category, &t.category),
        imported_payee: text(&t.imported_payee),
        notes: kept(&existing.notes, &t.notes),
        cleared: existing.cleared || t.cleared.value() == Some(&true),
        // A settled hold takes the booking's data: what it held is no longer what the bank says.
        raw_synced_data: (if is_settled {
            None
        } else {
            existing.raw_synced_data.clone()
        })
        .or_else(|| row.raw_synced_data.clone()),
        date: text(&t.date).filter(|_| options.update_dates),
        amount: (takes_amount && amount != existing.amount).then_some(amount),
    };
    // Raw data that is empty on both sides is written and not counted as a change.
    let raw_counts =
        truthy(&existing.raw_synced_data).is_some() || truthy(&row.raw_synced_data).is_some();
    let cleared_changed = fields.cleared != existing.cleared;
    let date_changed = fields
        .date
        .as_ref()
        .is_some_and(|date| *date != existing.date);
    let changed = fields.imported_id != existing.imported_id
        || fields.payee != existing.payee
        || fields.category != existing.category
        || fields.imported_payee != existing.imported_payee
        || fields.notes != existing.notes
        || cleared_changed
        || (raw_counts && fields.raw_synced_data != existing.raw_synced_data)
        || date_changed
        || fields.amount.is_some();
    if !changed {
        return Decision::Unchanged { id, kind };
    }
    let mut children = Vec::new();
    if existing.is_parent && (cleared_changed || date_changed) {
        for child in &existing.children {
            children.push(ChildUpdate {
                id: child.clone(),
                cleared: cleared_changed.then_some(fields.cleared),
                date: fields.date.clone().filter(|_| date_changed),
            });
        }
    }
    Decision::Update {
        id,
        kind,
        fields,
        children,
        booked: is_settled.then(|| Box::new(t.clone())),
    }
}
