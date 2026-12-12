use fgbudget_actual_orm::transaction;
use fgbudget_actual_queries::Date;
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;

use super::TransactionEdit;
use super::legs::Leg;
use super::transfer::sync_transfer;
use crate::base::{ChangeError, Columns, Now, flag, int, opt_text, update};

const TABLE: &str = "transactions";

/// What one row becomes. Upstream drops the category only when the edit names the account.
#[derive(Default)]
pub(super) struct Patch {
    pub account: Option<String>,
    pub date: Option<i64>,
    pub amount: Option<i64>,
    pub payee: Option<Option<String>>,
    pub category: Option<Option<String>>,
    pub notes: Option<Option<String>>,
    pub cleared: Option<bool>,
}

impl Patch {
    pub fn of(edit: &TransactionEdit, moved_offbudget: bool) -> Self {
        let category = if moved_offbudget {
            Some(None)
        } else {
            edit.category.clone()
        };
        Self {
            account: edit.account.clone(),
            date: edit.date.map(Date::to_yyyymmdd),
            amount: edit.amount,
            payee: edit.payee.clone(),
            category,
            notes: edit.notes.clone(),
            cleared: edit.cleared,
        }
    }
}

/// Writes the columns that change and, when any did, brings the transfer in line.
pub(super) async fn edit_leg<C: ConnectionTrait>(
    db: &C,
    now: Now,
    row: &transaction::Model,
    patch: Patch,
    changes: &mut Vec<Change>,
) -> Result<(), ChangeError> {
    let mut columns: Columns = Vec::new();
    let mut set_text = |column, old: &Option<String>, new: Option<Option<String>>| match new {
        Some(new) if &new != old => {
            columns.push((column, opt_text(new.as_deref())));
            Some(new)
        }
        _ => None,
    };
    let account = set_text("acct", &row.acct, patch.account.map(Some));
    let payee = set_text("description", &row.description, patch.payee);
    set_text("category", &row.category, patch.category);
    let notes = set_text("notes", &row.notes, patch.notes);
    if let Some(date) = patch.date.filter(|date| Some(*date) != row.date) {
        columns.push(("date", int(date)));
    }
    if let Some(amount) = patch.amount.filter(|amount| Some(*amount) != row.amount) {
        columns.push(("amount", int(amount)));
    }
    let was_cleared = row.cleared == Some(1);
    if let Some(cleared) = patch.cleared.filter(|cleared| *cleared != was_cleared) {
        columns.push(("cleared", flag(cleared)));
    }
    if columns.is_empty() {
        return Ok(());
    }
    changes.push(update(TABLE, &row.id, columns));
    let mut leg = Leg::of(row);
    leg.account = account.flatten().unwrap_or(leg.account);
    if let Some(payee) = payee {
        leg.payee = payee;
    }
    if let Some(notes) = notes {
        leg.notes = notes;
    }
    leg.date = patch.date.unwrap_or(leg.date);
    leg.amount = patch.amount.unwrap_or(leg.amount);
    sync_transfer(db, now, &leg, changes).await
}
