use fgbudget_actual_orm::transaction;
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use sea_orm::{ConnectionTrait, EntityTrait};

use super::legs::Leg;
use crate::base::{
    ChangeError, Now, flag, insert, int, is_offbudget, new_id, number, opt_text, text, tombstone,
    transfer_account, transfer_payee, update,
};

const TABLE: &str = "transactions";

/// Whether a transfer between the two accounts keeps no category: both on budget or both off,
/// upstream's `clearCategory` (server/transactions/transfer.ts).
pub(crate) async fn is_categoryless<C: ConnectionTrait>(
    db: &C,
    from: &str,
    to: &str,
) -> Result<bool, ChangeError> {
    Ok(is_offbudget(db, from).await? == is_offbudget(db, to).await?)
}

/// The other half of a new transfer from `leg` into `to`: `-amount`, the transfer payee of the
/// leg's account, uncleared, sorted by the time it is made. Returns its id.
pub(crate) async fn counterpart<C: ConnectionTrait>(
    db: &C,
    now: Now,
    leg: &Leg,
    to: &str,
    category: Option<&str>,
    changes: &mut Vec<Change>,
) -> Result<String, ChangeError> {
    let id = new_id();
    let payee = transfer_payee(db, &leg.account).await?;
    let amount = leg
        .amount
        .checked_neg()
        .ok_or(ChangeError::Invalid("amount out of range"))?;
    let mut columns = vec![
        ("acct", text(to)),
        ("amount", int(amount)),
        ("description", text(payee.id)),
        ("date", int(leg.date)),
        ("transferred_id", text(leg.id.as_str())),
        ("notes", opt_text(leg.notes.as_deref())),
        ("cleared", flag(false)),
        ("reconciled", flag(false)),
        ("sort_order", number(now.sort_order())),
        ("isParent", flag(false)),
        ("isChild", flag(false)),
    ];
    if let Some(category) = category {
        columns.push(("category", text(category)));
    }
    if let Some(schedule) = &leg.schedule {
        columns.push(("schedule", text(schedule.as_str())));
    }
    changes.push(insert(TABLE, &id, columns));
    Ok(id)
}

/// Undoes the transfer of `row`: the other half is deleted, or unlinked when it is a split
/// part, and `row` keeps no link. Upstream's `removeTransfer`.
pub(crate) async fn remove_transfer<C: ConnectionTrait>(
    db: &C,
    row: &str,
    other: &str,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    if let Some(found) = transaction::Entity::find_by_id(other).one(db).await? {
        if found.is_child == Some(1) {
            let unlink = vec![
                ("transferred_id", Value::Null),
                ("description", Value::Null),
            ];
            changes.push(update(TABLE, other, unlink));
        } else {
            changes.push(tombstone(TABLE, other));
        }
    }
    changes.push(update(TABLE, row, vec![("transferred_id", Value::Null)]));
    Ok(())
}

/// Brings the other half of an edited leg in line with its payee, upstream's `onUpdate` for
/// a row that is not a split parent: added, removed, or rewritten from the leg.
pub(crate) async fn sync_transfer<C: ConnectionTrait>(
    db: &C,
    now: Now,
    leg: &Leg,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    let to = transfer_account(db, leg.payee.as_deref()).await?;
    if to.as_deref() == Some(leg.account.as_str()) {
        return Err(ChangeError::Invalid(
            "a transfer must go to another account",
        ));
    }
    let other = match &leg.transfer_id {
        Some(id) => transaction::Entity::find_by_id(id.as_str()).one(db).await?,
        None => None,
    };
    match (to, other) {
        (Some(to), None) => {
            let id = counterpart(db, now, leg, &to, None, changes).await?;
            changes.push(update(TABLE, &leg.id, vec![("transferred_id", text(id))]));
            if is_categoryless(db, &leg.account, &to).await? {
                changes.push(update(TABLE, &leg.id, vec![("category", Value::Null)]));
            }
        }
        (None, Some(other)) => remove_transfer(db, &leg.id, &other.id, changes).await?,
        (None, None) => {
            if let Some(dangling) = &leg.transfer_id {
                remove_transfer(db, &leg.id, dangling, changes).await?;
            }
        }
        (Some(to), Some(other)) => {
            let payee = transfer_payee(db, &leg.account).await?;
            let amount = leg
                .amount
                .checked_neg()
                .ok_or(ChangeError::Invalid("amount out of range"))?;
            // Upstream's `updateTransfer` leaves the other half's date and cleared state alone.
            let columns = vec![
                ("acct", text(to.as_str())),
                ("description", text(payee.id)),
                ("notes", opt_text(leg.notes.as_deref())),
                ("amount", int(amount)),
                ("schedule", opt_text(leg.schedule.as_deref())),
            ];
            changes.push(update(TABLE, &other.id, columns));
            if is_categoryless(db, &leg.account, &to).await? {
                changes.push(update(TABLE, &leg.id, vec![("category", Value::Null)]));
                changes.push(update(TABLE, &other.id, vec![("category", Value::Null)]));
            }
        }
    }
    Ok(())
}
