use std::collections::HashSet;

use fgbudget_changes::{Imported, NewPart, NewTransaction, TransactionEdit};
use fgbudget_import::{Existing, Update};
use fgbudget_rules::Transaction;

pub(crate) const MAX_IMPORTED_CHARS: usize = 512;
pub(crate) const MAX_NOTES_CHARS: usize = 10_000;

pub(crate) struct Add {
    pub new: NewTransaction,
    pub raw_synced_data: Option<String>,
}

pub(crate) struct Edit {
    pub id: String,
    pub edit: TransactionEdit,
    pub schedule: Option<String>,
    pub imported: Imported,
    /// The row is a retired hold the bank reports again: it comes back before it is edited.
    pub is_revived: bool,
}

impl Edit {
    /// Whether the bank's row says nothing the stored one does not.
    pub(crate) fn is_empty(&self) -> bool {
        !self.is_revived
            && self.schedule.is_none()
            && self.edit == TransactionEdit::default()
            && self.imported.imported_id.is_none()
            && self.imported.imported_payee.is_none()
            && self.imported.raw_synced_data.is_none()
    }
}

impl Edit {
    /// A retired hold brought back as the bank reports it now.
    pub(crate) fn revived(mut self, raw_synced_data: Option<String>) -> Self {
        self.is_revived = true;
        self.imported.raw_synced_data = raw_synced_data;
        self
    }

    /// A retired hold brought back with nothing else to change.
    pub(crate) fn revival(id: &str, raw_synced_data: Option<String>) -> Self {
        let edit = Self {
            id: id.to_owned(),
            edit: TransactionEdit::default(),
            schedule: None,
            imported: Imported::default(),
            is_revived: false,
        };
        edit.revived(raw_synced_data)
    }
}

/// The ids a planned row may name: what the budget holds live, and the payees this plan makes.
pub(crate) struct Live {
    pub payees: HashSet<String>,
    pub categories: HashSet<String>,
    pub schedules: HashSet<String>,
}

impl Live {
    pub(crate) fn payee(&self, id: Option<&String>) -> Option<String> {
        id.filter(|id| self.payees.contains(*id)).cloned()
    }

    pub(crate) fn category(&self, id: Option<&String>) -> Option<String> {
        id.filter(|id| self.categories.contains(*id)).cloned()
    }
}

pub(crate) fn bounded(text: Option<&String>, max: usize) -> Option<String> {
    let text: String = text?.chars().take(max).collect();
    (!text.is_empty()).then_some(text)
}

pub(crate) fn added(
    t: &Transaction,
    parts: &[Transaction],
    imported_id: Option<String>,
    account: &str,
    live: &Live,
) -> Option<NewTransaction> {
    // An id too long to store would be imported again at every sync.
    if imported_id
        .as_ref()
        .is_some_and(|id| id.chars().count() > MAX_IMPORTED_CHARS)
    {
        return None;
    }
    let amount = t.amount.value().copied().unwrap_or(0);
    let payee = live.payee(t.payee.value());
    // A rule's split that does not add up is added whole: the budget refuses a broken split.
    let is_whole = parts.is_empty()
        || parts
            .iter()
            .map(|p| p.amount.value().copied().unwrap_or(0))
            .sum::<i64>()
            != amount;
    let parts = if is_whole { &[] } else { parts };
    Some(NewTransaction {
        schedule: t
            .schedule
            .value()
            .filter(|id| live.schedules.contains(*id))
            .cloned(),
        id: t.id.clone()?,
        account: account.to_owned(),
        date: t.date.value()?.parse().ok()?,
        amount,
        category: live.category(t.category.value()),
        notes: bounded(t.notes.value(), MAX_NOTES_CHARS),
        cleared: t.cleared.value().copied().unwrap_or(true),
        imported_id: imported_id.filter(|id| !id.is_empty()),
        imported_payee: bounded(t.imported_payee.value(), MAX_IMPORTED_CHARS),
        parts: parts
            .iter()
            .map(|part| {
                Some(NewPart {
                    id: part.id.clone()?,
                    amount: part.amount.value().copied().unwrap_or(0),
                    payee: live
                        .payee(part.payee.value())
                        .filter(|id| Some(id) != payee.as_ref()),
                    category: live.category(part.category.value()),
                    notes: bounded(part.notes.value(), MAX_NOTES_CHARS),
                })
            })
            .collect::<Option<Vec<_>>>()?,
        payee,
    })
}

/// Only what differs from the stored row is written, so an untouched payee starts no transfer.
pub(crate) fn edited(fields: Update, stored: &Existing, live: &Live) -> Edit {
    let mut edit = TransactionEdit::default();
    let payee = live.payee(fields.payee.as_ref());
    if payee.is_some() && payee != stored.payee {
        edit.payee = Some(payee);
    }
    let category = live.category(fields.category.as_ref());
    if category.is_some() && category != stored.category && !stored.is_parent {
        edit.category = Some(category);
    }
    if fields.notes.is_some() && fields.notes != stored.notes {
        edit.notes = Some(bounded(fields.notes.as_ref(), MAX_NOTES_CHARS));
    }
    if fields.cleared != stored.cleared {
        edit.cleared = Some(fields.cleared);
    }
    edit.date = fields
        .date
        .filter(|date| *date != stored.date)
        .and_then(|date| date.parse().ok());
    edit.amount = fields
        .amount
        .filter(|amount| *amount != stored.amount && !stored.is_parent);
    let changed =
        |new: Option<String>, old: &Option<String>| new.filter(|new| Some(new) != old.as_ref());
    Edit {
        id: stored.id.clone(),
        edit,
        schedule: None,
        is_revived: false,
        imported: Imported {
            imported_id: bounded(
                changed(fields.imported_id, &stored.imported_id).as_ref(),
                MAX_IMPORTED_CHARS,
            ),
            imported_payee: bounded(
                changed(fields.imported_payee, &stored.imported_payee).as_ref(),
                MAX_IMPORTED_CHARS,
            ),
            raw_synced_data: changed(fields.raw_synced_data, &stored.raw_synced_data),
        },
    }
}
