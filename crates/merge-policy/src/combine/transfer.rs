use std::collections::HashSet;

use fgbudget_changes::StoredTransaction;

use super::fields::merged_row;
use crate::{Leg, Refusal};

/// A transfer between two accounts on the same side of the budget keeps no category.
fn is_categoryless(a: Option<&str>, b: Option<&str>, offbudget: &HashSet<String>) -> bool {
    let is_off = |id: Option<&str>| id.is_some_and(|id| offbudget.contains(id));
    is_off(a) == is_off(b)
}

fn mirrored(amount: i64) -> Result<i64, Refusal> {
    amount.checked_neg().ok_or(Refusal::Amount)
}

/// Keeps the merged row a transfer when either row was one, and writes the other halves:
/// one half is linked to the merged row at its amount; of two halves the kept row's absorbs
/// the other by the same field policy. Transfers into different accounts are not one transfer.
pub(crate) fn link(
    kept: &Leg,
    absorbed: &Leg,
    merged: &mut StoredTransaction,
    offbudget: &HashSet<String>,
    targets: &mut Vec<StoredTransaction>,
) -> Result<(), Refusal> {
    let kept_half = kept.other_half.as_ref().filter(|_| kept.is_transfer());
    let absorbed_half = absorbed
        .other_half
        .as_ref()
        .filter(|_| absorbed.is_transfer());
    let half = match (kept_half, absorbed_half) {
        (None, None) => return Ok(()),
        (Some(half), None) => {
            merged.payee = kept.row.payee.clone();
            half.clone()
        }
        (None, Some(half)) => {
            merged.payee = absorbed.row.payee.clone();
            half.clone()
        }
        (Some(mine), Some(other)) => {
            if mine.account != other.account {
                return Err(Refusal::DifferentTransfers);
            }
            merged.payee = kept.row.payee.clone();
            targets.push(StoredTransaction {
                tombstone: true,
                transfer_id: None,
                ..other.clone()
            });
            merged_row(mine, other)
        }
    };
    let is_plain = is_categoryless(
        merged.account.as_deref(),
        half.account.as_deref(),
        offbudget,
    );
    if is_plain {
        merged.category = None;
    }
    merged.transfer_id = Some(half.id.clone());
    targets.push(StoredTransaction {
        amount: mirrored(merged.amount)?,
        transfer_id: Some(merged.id.clone()),
        category: half.category.clone().filter(|_| !is_plain),
        ..half
    });
    Ok(())
}
