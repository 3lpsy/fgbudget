use std::collections::HashMap;

use fgbudget_actual_queries::Transaction;
use fgbudget_changes::TransactionEdit;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_sync_core::Change;
use fgbudget_wire::{BulkPreviousData, BulkRowData, BulkSkipData, BulkSkipReason};

use super::target::{Target, is_transfer};

/// What a bulk action will do, before anything is written.
#[derive(Default)]
pub(super) struct Planned {
    /// One edit per row the action applies to; a row it already matches is among them.
    pub edits: Vec<(String, TransactionEdit)>,
    /// Changes that go ahead of the edits (a new payee), or a delete's own.
    pub changes: Vec<Change>,
    pub applied: u32,
    pub skipped: Vec<BulkSkipData>,
    /// What each applied row holds now.
    pub previous: Vec<BulkPreviousData>,
    /// The applied rows the inbox no longer asks about: filed under a category, or deleted.
    pub filed: Vec<String>,
}

impl Planned {
    pub fn skip(&mut self, id: &str, reason: BulkSkipReason) {
        self.skipped.push(BulkSkipData {
            id: id.to_owned(),
            reason,
        });
    }
}

fn previous(row: &Transaction) -> BulkPreviousData {
    BulkPreviousData {
        id: row.id.clone(),
        category_id: row.category.clone(),
        payee_id: row.payee.clone().filter(|_| !is_transfer(row)),
        cleared: row.cleared,
    }
}

/// Plans an action that edits fields: `edit_of` says what a row becomes, or why it is
/// left alone.
pub(super) fn plan(
    targets: &[Target],
    lookup: &Lookup,
    mut edit_of: impl FnMut(&Transaction) -> Result<TransactionEdit, BulkSkipReason>,
) -> Planned {
    let mut planned = Planned::default();
    for target in targets {
        let open = target.open_row(lookup);
        match open.and_then(|row| Ok((row, edit_of(row)?))) {
            Ok((row, edit)) => {
                planned.previous.push(previous(row));
                if matches!(edit.category, Some(Some(_))) {
                    planned.filed.push(row.id.clone());
                }
                planned.edits.push((row.id.clone(), edit));
                planned.applied += 1;
            }
            Err(reason) => planned.skip(&target.id, reason),
        }
    }
    planned
}

/// A category goes on a plain transaction: a transfer has none of its own to choose, and a
/// split keeps its categories on its parts.
pub(super) fn set_category(
    category: Option<&str>,
) -> impl Fn(&Transaction) -> Result<TransactionEdit, BulkSkipReason> {
    move |row| {
        if is_transfer(row) {
            return Err(BulkSkipReason::Transfer);
        }
        if row.is_parent {
            return Err(BulkSkipReason::Split);
        }
        Ok(TransactionEdit {
            category: Some(category.map(str::to_owned)),
            ..TransactionEdit::default()
        })
    }
}

/// A transfer's payee is its other account: a typed payee would end the transfer.
pub(super) fn set_payee(
    payee: Option<&str>,
) -> impl Fn(&Transaction) -> Result<TransactionEdit, BulkSkipReason> {
    move |row| {
        if is_transfer(row) {
            return Err(BulkSkipReason::Transfer);
        }
        Ok(TransactionEdit {
            payee: Some(payee.map(str::to_owned)),
            ..TransactionEdit::default()
        })
    }
}

pub(super) fn set_cleared(
    cleared: bool,
) -> impl Fn(&Transaction) -> Result<TransactionEdit, BulkSkipReason> {
    move |_| {
        Ok(TransactionEdit {
            cleared: Some(cleared),
            ..TransactionEdit::default()
        })
    }
}

/// Puts back the fields each row was sent with. On a transfer only `cleared` is written,
/// and on a split no category: the setters never changed the others. A category or payee
/// that is gone since leaves its row alone.
pub(super) fn restore<'a>(
    rows: &'a [BulkRowData],
    lookup: &'a Lookup,
) -> impl Fn(&Transaction) -> Result<TransactionEdit, BulkSkipReason> + 'a {
    let wanted: HashMap<&str, &BulkRowData> =
        rows.iter().map(|row| (row.id.as_str(), row)).collect();
    move |row| {
        let sent = wanted
            .get(row.id.as_str())
            .ok_or(BulkSkipReason::NotFound)?;
        let is_fixed = is_transfer(row);
        let category = sent.category_id.clone();
        let category = category.filter(|_| !is_fixed && !row.is_parent);
        let payee = sent.payee_id.clone().filter(|_| !is_fixed);
        if let Some(Some(id)) = &category
            && !lookup.categories.contains_key(id)
        {
            return Err(BulkSkipReason::Stale);
        }
        let is_payee = |id: &String| {
            let found = lookup.payees.get(id);
            found.is_some_and(|payee| payee.transfer_account.is_none())
        };
        if let Some(Some(id)) = &payee
            && !is_payee(id)
        {
            return Err(BulkSkipReason::Stale);
        }
        Ok(TransactionEdit {
            category,
            payee,
            cleared: sent.cleared,
            ..TransactionEdit::default()
        })
    }
}
