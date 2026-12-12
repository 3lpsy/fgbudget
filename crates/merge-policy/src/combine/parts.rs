use fgbudget_changes::StoredTransaction;

use crate::{Leg, Refusal};

fn ensure_adds_up(parts: &[StoredTransaction], amount: i64) -> Result<(), Refusal> {
    let total = parts
        .iter()
        .try_fold(0_i64, |total, part| total.checked_add(part.amount));
    if total == Some(amount) {
        Ok(())
    } else {
        Err(Refusal::SplitAmount)
    }
}

/// The merged row's parts. A split kept row keeps its own, which follow its date, cleared
/// state and payee; a plain kept row takes the absorbed split's parts as new rows. Either
/// way they must add up to the merged amount exactly.
pub(crate) fn carry(
    kept: &Leg,
    absorbed: &Leg,
    merged: &mut StoredTransaction,
    new_id: &mut dyn FnMut() -> String,
    targets: &mut Vec<StoredTransaction>,
) -> Result<(), Refusal> {
    if !kept.row.is_parent && !absorbed.row.is_parent {
        return Ok(());
    }
    let is_linked = |part: &StoredTransaction| part.transfer_id.is_some();
    if merged.transfer_id.is_some() || absorbed.parts.iter().any(is_linked) {
        return Err(Refusal::SplitTransfer);
    }
    merged.category = None;
    if kept.row.is_parent {
        ensure_adds_up(&kept.parts, merged.amount)?;
        for part in &kept.parts {
            let follows = part.payee == kept.row.payee;
            targets.push(StoredTransaction {
                date: merged.date,
                cleared: merged.cleared,
                payee: if follows {
                    merged.payee.clone()
                } else {
                    part.payee.clone()
                },
                ..part.clone()
            });
        }
        return Ok(());
    }
    ensure_adds_up(&absorbed.parts, merged.amount)?;
    merged.is_parent = true;
    merged.error = None;
    for part in &absorbed.parts {
        let follows = part.payee == absorbed.row.payee;
        targets.push(StoredTransaction {
            id: new_id(),
            account: merged.account.clone(),
            date: merged.date,
            amount: part.amount,
            payee: if follows {
                merged.payee.clone()
            } else {
                part.payee.clone()
            },
            category: part.category.clone(),
            notes: part.notes.clone(),
            cleared: merged.cleared,
            is_child: true,
            parent_id: Some(merged.id.clone()),
            sort_order: part.sort_order,
            ..StoredTransaction::default()
        });
    }
    Ok(())
}
