use fgbudget_actual_orm::transaction;
use fgbudget_actual_queries::Date;
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::new::{ensure_date, ensure_parts_add_up};
use super::patch::{Patch, edit_leg};
use super::transfer::remove_transfer;
use crate::base::{
    ChangeError, Columns, Now, ensure_amount, ensure_id, ensure_notes, flag, int, is_offbudget,
    live_account, live_category, live_parts, live_payee, live_transaction, opt_text, text, update,
};

const TABLE: &str = "transactions";

/// The fields to change; `None` leaves one as it is, `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransactionEdit {
    pub account: Option<String>,
    pub date: Option<Date>,
    pub amount: Option<i64>,
    pub payee: Option<Option<String>>,
    pub category: Option<Option<String>>,
    pub notes: Option<Option<String>>,
    pub cleared: Option<bool>,
}

/// Upstream's `updateTransaction` with `onUpdate`. A parent passes account, date, cleared and
/// a matching payee to its parts and keeps amount and category; a part's amount changes only
/// while the parts add up. A payee change adds, rewrites or removes the transfer's other half;
/// off budget drops the category. Rows: the changed columns of the row, its parts and halves.
pub async fn edit_transaction<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    edit: &TransactionEdit,
) -> Result<Vec<Change>, ChangeError> {
    validate(db, edit, None).await?;
    edit_checked(db, now, id, edit).await
}

/// The edit itself, once `validate` passed what it names.
pub(super) async fn edit_checked<C: ConnectionTrait>(
    db: &C,
    now: Now,
    id: &str,
    edit: &TransactionEdit,
) -> Result<Vec<Change>, ChangeError> {
    let row = live_transaction(db, id).await?;
    let mut changes = Vec::new();
    if row.is_parent == Some(1) {
        edit_parent(db, now, &row, edit, &mut changes).await?;
    } else if row.is_child == Some(1) {
        edit_part(db, now, &row, edit, &mut changes).await?;
    } else {
        let moved = moved_offbudget(db, edit).await?;
        edit_leg(db, now, &row, Patch::of(edit, moved), &mut changes).await?;
    }
    Ok(changes)
}

/// Checks what an edit names. `made` is a payee the same change creates ahead of the edit:
/// the budget does not hold it yet.
pub(super) async fn validate<C: ConnectionTrait>(
    db: &C,
    edit: &TransactionEdit,
    made: Option<&str>,
) -> Result<(), ChangeError> {
    if let Some(account) = &edit.account {
        live_account(db, account).await?;
    }
    if let Some(Some(payee)) = &edit.payee
        && Some(payee.as_str()) != made
    {
        live_payee(db, payee).await?;
    }
    if let Some(Some(category)) = &edit.category {
        live_category(db, category).await?;
    }
    if let Some(date) = edit.date {
        ensure_date(date)?;
    }
    if let Some(amount) = edit.amount {
        ensure_amount(amount)?;
    }
    if let Some(notes) = &edit.notes {
        ensure_notes(notes.as_deref())?;
    }
    Ok(())
}

async fn moved_offbudget<C: ConnectionTrait>(
    db: &C,
    edit: &TransactionEdit,
) -> Result<bool, ChangeError> {
    match &edit.account {
        Some(account) => is_offbudget(db, account).await,
        None => Ok(false),
    }
}

async fn edit_parent<C: ConnectionTrait>(
    db: &C,
    now: Now,
    row: &transaction::Model,
    edit: &TransactionEdit,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    if edit.amount.is_some_and(|amount| Some(amount) != row.amount) {
        return Err(ChangeError::Refused(
            "a split's amount is the sum of its parts",
        ));
    }
    if edit.category.is_some() {
        return Err(ChangeError::Refused(
            "a split's categories are on its parts",
        ));
    }
    let moved = moved_offbudget(db, edit).await?;
    let mut columns: Columns = Vec::new();
    if let Some(account) = edit
        .account
        .as_ref()
        .filter(|a| Some(*a) != row.acct.as_ref())
    {
        columns.push(("acct", text(account.as_str())));
    }
    if let Some(date) = edit
        .date
        .map(Date::to_yyyymmdd)
        .filter(|d| Some(*d) != row.date)
    {
        columns.push(("date", int(date)));
    }
    if let Some(cleared) = edit.cleared.filter(|c| *c != (row.cleared == Some(1))) {
        columns.push(("cleared", flag(cleared)));
    }
    if let Some(payee) = edit.payee.as_ref().filter(|p| **p != row.description) {
        columns.push(("description", opt_text(payee.as_deref())));
    }
    if let Some(notes) = edit.notes.as_ref().filter(|n| **n != row.notes) {
        columns.push(("notes", opt_text(notes.as_deref())));
    }
    if columns.is_empty() {
        return Ok(());
    }
    changes.push(update(TABLE, &row.id, columns));
    for part in live_parts(db, &row.id).await? {
        // Upstream's makeChild: a part follows its parent, and keeps a payee of its own.
        let payee = match &edit.payee {
            Some(new) if part.description == row.description => Some(new.clone()),
            _ => None,
        };
        let patch = Patch {
            account: edit.account.clone(),
            date: edit.date.map(Date::to_yyyymmdd),
            cleared: edit.cleared,
            payee,
            category: moved.then_some(None),
            ..Patch::default()
        };
        edit_leg(db, now, &part, patch, changes).await?;
    }
    if let Some(other) = &row.transferred_id {
        remove_transfer(db, &row.id, other, changes).await?;
    }
    Ok(())
}

async fn edit_part<C: ConnectionTrait>(
    db: &C,
    now: Now,
    row: &transaction::Model,
    edit: &TransactionEdit,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    if edit.account.is_some() || edit.date.is_some() || edit.cleared.is_some() {
        return Err(ChangeError::Invalid(
            "a part takes its account, date and cleared state from its parent",
        ));
    }
    let parent_id = row.parent_id.as_deref().unwrap_or_default();
    ensure_id(parent_id)?;
    if let Some(amount) = edit.amount {
        let parent = live_transaction(db, parent_id).await?;
        let mut amounts: Vec<i64> = live_parts(db, parent_id)
            .await?
            .iter()
            .filter(|part| part.id != row.id)
            .map(|part| part.amount.unwrap_or_default())
            .collect();
        amounts.push(amount);
        ensure_parts_add_up(parent.amount.unwrap_or_default(), &amounts)?;
    }
    let patch = Patch {
        amount: edit.amount,
        payee: edit.payee.clone(),
        category: edit.category.clone(),
        notes: edit.notes.clone(),
        ..Patch::default()
    };
    edit_leg(db, now, row, patch, changes).await
}
