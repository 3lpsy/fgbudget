use std::collections::HashSet;

use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

use super::legs::Leg;
use super::new::ensure_parts_add_up;
use super::parts::{NewLeg, keep_part, new_part};
use super::transfer::remove_transfer;
use crate::base::{
    ChangeError, Now, ensure_amount, ensure_id, ensure_notes, flag, is_offbudget, live_category,
    live_parts, live_payee, live_transaction, tombstone, update,
};

const TABLE: &str = "transactions";
const MAX_PARTS: usize = 500;

/// One part of a split being made or replaced. An `id` that is a live part of the split
/// keeps that part; any other id makes a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPart {
    pub id: String,
    pub amount: i64,
    /// None takes the parent's payee, as upstream's `makeChild` does.
    pub payee: Option<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
}

/// Upstream's `updateTransaction` with `subtransactions`: splits a transaction or replaces a
/// split's parts, which must add up. Kept parts keep their order, new ones go below (`-1, -2`),
/// left-out ones are deleted. Rows: the parent flagged, each part with its parent's account,
/// date and cleared state, and the transfers of parts paid to transfer payees.
pub async fn split_transaction<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    parts: &[SplitPart],
) -> Result<Vec<Change>, ChangeError> {
    let parent = live_transaction(db, id).await?;
    if parent.is_child == Some(1) {
        return Err(ChangeError::Invalid("a part cannot be split"));
    }
    validate(parts, id)?;
    let amounts: Vec<i64> = parts.iter().map(|part| part.amount).collect();
    ensure_parts_add_up(parent.amount.unwrap_or_default(), &amounts)?;
    let account = parent.acct.clone().unwrap_or_default();
    let offbudget = is_offbudget(db, &account).await?;
    let existing = live_parts(db, id).await?;
    let mut changes = Vec::new();
    if parent.is_parent != Some(1) {
        changes.push(update(TABLE, id, vec![("isParent", flag(true))]));
    }
    // The app numbers a new part below the lowest live one, deleted or kept.
    let lowest = existing
        .iter()
        .map(|part| part.sort_order.unwrap_or_default())
        .fold(0.0_f64, f64::min);
    let mut fresh = 0.0;
    let mut kept = HashSet::new();
    let mut later = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let payee = part.payee.clone().or_else(|| parent.description.clone());
        if let Some(payee) = &payee {
            live_payee(db, payee).await?;
        }
        let category = match &part.category {
            Some(category) if !offbudget => Some(live_category(db, category).await?.id),
            _ => None,
        };
        let leg = Leg {
            id: part.id.clone(),
            payee,
            notes: part.notes.clone(),
            amount: part.amount,
            transfer_id: None,
            ..Leg::of(&parent)
        };
        match existing.iter().find(|row| row.id == part.id) {
            Some(row) => {
                kept.insert(row.id.as_str());
                keep_part(db, now, row, &parent, leg, category, &mut changes).await?;
            }
            None => {
                let sort_order = if existing.is_empty() {
                    -(index as f64 + 1.0)
                } else {
                    fresh -= 1.0;
                    lowest + fresh
                };
                let new = NewLeg {
                    leg,
                    category,
                    sort_order,
                };
                new_part(db, now, &parent, new, &mut changes, &mut later).await?;
            }
        }
    }
    for row in existing
        .iter()
        .filter(|row| !kept.contains(row.id.as_str()))
    {
        changes.push(tombstone(TABLE, &row.id));
        if let Some(other) = &row.transferred_id {
            remove_transfer(db, &row.id, other, &mut changes).await?;
        }
    }
    changes.extend(later);
    if let Some(other) = &parent.transferred_id {
        remove_transfer(db, id, other, &mut changes).await?;
    }
    Ok(changes)
}

/// Turns a split back into a plain transaction: every part deleted with its transfer, the
/// parent unflagged. Its category stays as stored, as when a client deletes the last part.
pub async fn unsplit_transaction<C: ConnectionTrait>(
    db: &C,
    id: &str,
) -> Result<Vec<Change>, ChangeError> {
    let parent = live_transaction(db, id).await?;
    if parent.is_parent != Some(1) {
        return Err(ChangeError::Invalid("only a split can be unsplit"));
    }
    let mut changes = Vec::new();
    for part in live_parts(db, id).await? {
        changes.push(tombstone(TABLE, &part.id));
        if let Some(other) = &part.transferred_id {
            remove_transfer(db, &part.id, other, &mut changes).await?;
        }
    }
    let plain = vec![("isParent", flag(false)), ("error", Value::Null)];
    changes.push(update(TABLE, id, plain));
    Ok(changes)
}

fn validate(parts: &[SplitPart], parent: &str) -> Result<(), ChangeError> {
    if parts.is_empty() || parts.len() > MAX_PARTS {
        return Err(ChangeError::Invalid("a split needs 1 to 500 parts"));
    }
    let mut ids = HashSet::new();
    for part in parts {
        ensure_id(&part.id)?;
        for id in [&part.payee, &part.category].into_iter().flatten() {
            ensure_id(id)?;
        }
        ensure_amount(part.amount)?;
        ensure_notes(part.notes.as_deref())?;
        if part.id == parent || !ids.insert(part.id.as_str()) {
            return Err(ChangeError::Invalid("every part needs its own id"));
        }
    }
    Ok(())
}
