use std::collections::HashSet;

use fgbudget_changes::StoredTransaction;

use super::fields::merged_row;
use super::{parts, transfer};
use crate::{Leg, Refusal};

fn ensure_mergeable(kept: &Leg, absorbed: &Leg) -> Result<(), Refusal> {
    if kept.row.id == absorbed.row.id {
        return Err(Refusal::SameRow);
    }
    if kept.row.is_child || absorbed.row.is_child {
        return Err(Refusal::Part);
    }
    if kept.row.starting_balance_flag || absorbed.row.starting_balance_flag {
        return Err(Refusal::StartingBalance);
    }
    if kept.is_locked() || absorbed.is_locked() {
        return Err(Refusal::Reconciled);
    }
    if kept.row.account != absorbed.row.account {
        return Err(Refusal::DifferentAccounts);
    }
    if kept.row.amount.signum() * absorbed.row.amount.signum() < 0 {
        return Err(Refusal::OppositeSigns);
    }
    Ok(())
}

/// Merges `absorbed` into `kept`, both in one account: every row the merge leaves different,
/// as it must be stored. The kept row comes first and keeps its id; the absorbed one, its
/// parts and a second transfer's other half end deleted. `is_virtual` says the absorbed row
/// is a bank's incoming row the budget never held, so nothing is written for it.
pub fn combine(
    kept: &Leg,
    absorbed: &Leg,
    is_virtual: bool,
    offbudget: &HashSet<String>,
    new_id: &mut dyn FnMut() -> String,
) -> Result<Vec<StoredTransaction>, Refusal> {
    ensure_mergeable(kept, absorbed)?;
    let mut merged = merged_row(&kept.row, &absorbed.row);
    let mut halves = Vec::new();
    transfer::link(kept, absorbed, &mut merged, offbudget, &mut halves)?;
    let mut carried = Vec::new();
    parts::carry(kept, absorbed, &mut merged, new_id, &mut carried)?;

    let mut targets = vec![merged];
    targets.extend(carried);
    targets.extend(halves);
    if !is_virtual {
        let gone = std::iter::once(&absorbed.row).chain(&absorbed.parts);
        targets.extend(gone.map(|row| StoredTransaction {
            tombstone: true,
            transfer_id: None,
            ..row.clone()
        }));
    }
    Ok(targets)
}
