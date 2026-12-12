use std::collections::HashSet;

use fgbudget_changes::StoredTransaction;

use crate::candidates::{allowed, closeness};
use crate::{Leg, Limits, Refusal};

fn ensure_linkable(first: &Leg, second: &Leg, limits: &Limits) -> Result<(), Refusal> {
    let (a, b) = (&first.row, &second.row);
    if a.id == b.id {
        return Err(Refusal::SameRow);
    }
    let is_split = |row: &StoredTransaction| row.is_child || row.is_parent;
    if is_split(a) || is_split(b) {
        return Err(Refusal::LinkSplit);
    }
    if a.starting_balance_flag || b.starting_balance_flag {
        return Err(Refusal::LinkStartingBalance);
    }
    if a.transfer_id.is_some() || b.transfer_id.is_some() {
        return Err(Refusal::LinkTransfer);
    }
    if first.is_locked() || second.is_locked() {
        return Err(Refusal::Reconciled);
    }
    if a.account.is_none() || a.account == b.account {
        return Err(Refusal::LinkSameAccount);
    }
    let Some((off, days)) = closeness(a, b) else {
        return Err(Refusal::LinkSameSigns);
    };
    if off > allowed(a.amount, b.amount, limits.tolerance_percent) {
        return Err(Refusal::LinkAmount);
    }
    if days > limits.window_days {
        return Err(Refusal::LinkDate);
    }
    Ok(())
}

/// Links two plain rows of two accounts as one transfer, as a client stores it: each takes the
/// other account's transfer payee (`payees`, first's then second's) and the other's id, and
/// keeps its amount, date, cleared state and bank identity. Within one side of the budget
/// neither keeps a category; across it both keep theirs, as upstream does.
pub fn link(
    first: &Leg,
    second: &Leg,
    payees: (&str, &str),
    offbudget: &HashSet<String>,
    limits: &Limits,
) -> Result<Vec<StoredTransaction>, Refusal> {
    ensure_linkable(first, second, limits)?;
    let is_off = |row: &StoredTransaction| {
        let account = row.account.as_deref();
        account.is_some_and(|id| offbudget.contains(id))
    };
    let is_categoryless = is_off(&first.row) == is_off(&second.row);
    let half =
        |row: &StoredTransaction, other: &StoredTransaction, payee: &str| StoredTransaction {
            payee: Some(payee.to_owned()),
            transfer_id: Some(other.id.clone()),
            category: row.category.clone().filter(|_| !is_categoryless),
            ..row.clone()
        };
    Ok(vec![
        half(&first.row, &second.row, payees.1),
        half(&second.row, &first.row, payees.0),
    ])
}
