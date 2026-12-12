use fgbudget_changes::{StoredTransaction, new_id};
use fgbudget_import::{BankRow, Existing, Update};

use super::build::{Live, MAX_IMPORTED_CHARS, MAX_NOTES_CHARS, bounded};

/// A bank row an import matched, for the first time, to a transaction the budget held: made
/// through the merge path, so it is recorded and can be split apart.
pub(crate) struct Join {
    pub kept_id: String,
    /// The bank's row as it would have been added, under an id of its own.
    pub incoming: StoredTransaction,
}

/// The bank's side of a first match. It carries the payee, category and notes the import
/// gave it only where the stored row has none: the merge prefers the stored ones anyway, and
/// a later split-apart must not hand the bank's row a person's choices.
pub(crate) fn joined(
    fields: Update,
    stored: &Existing,
    bank: &BankRow,
    account: &str,
    live: &Live,
) -> Option<Join> {
    let date: i64 = bank.date.as_deref()?.replace('-', "").parse().ok()?;
    let given = |new: Option<String>, old: &Option<String>| new.filter(|_| old.is_none());
    Some(Join {
        kept_id: stored.id.clone(),
        incoming: StoredTransaction {
            id: new_id(),
            account: Some(account.to_owned()),
            date: Some(date),
            amount: bank.amount,
            payee: given(live.payee(fields.payee.as_ref()), &stored.payee),
            category: given(live.category(fields.category.as_ref()), &stored.category),
            notes: given(
                bounded(fields.notes.as_ref(), MAX_NOTES_CHARS),
                &stored.notes,
            ),
            cleared: bank.booked,
            imported_id: bounded(fields.imported_id.as_ref(), MAX_IMPORTED_CHARS),
            imported_payee: bounded(fields.imported_payee.as_ref(), MAX_IMPORTED_CHARS),
            raw_synced_data: fields.raw_synced_data,
            ..StoredTransaction::default()
        },
    })
}

/// Whether a match is the first meeting of a bank row and a transaction that never came
/// from a bank. A split whose amount the bank disputes keeps upstream's plain update: its
/// parts would no longer add up.
pub(crate) fn is_first_join(stored: &Existing, bank: &BankRow) -> bool {
    stored.imported_id.is_none()
        && !stored.is_child
        && !(stored.is_parent && stored.amount != bank.amount)
}
