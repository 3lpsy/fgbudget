use fgbudget_changes::StoredTransaction;

use crate::leg::is_bank;
use crate::{Side, bank_side};

fn held(text: &Option<String>) -> Option<String> {
    text.clone().filter(|text| !text.is_empty())
}

fn written(text: &Option<String>) -> Option<String> {
    text.clone().filter(|text| !text.trim().is_empty())
}

/// The field policy for one pair of rows. The bank's facts (amount, date, imported id and
/// payee, raw row) come from the bank's row, and cleared holds if either is. The person's
/// facts (payee, category, notes) come from the row a person entered where it holds any,
/// else from the other; with two bank rows or none, the kept row is the person's.
pub(crate) fn merged_row(
    kept: &StoredTransaction,
    absorbed: &StoredTransaction,
) -> StoredTransaction {
    let bank = match bank_side(kept, absorbed) {
        Side::Kept => kept,
        Side::Absorbed => absorbed,
    };
    let (person, other) = if is_bank(kept) && !is_bank(absorbed) {
        (absorbed, kept)
    } else {
        (kept, absorbed)
    };
    let lender = if std::ptr::eq(bank, kept) {
        absorbed
    } else {
        kept
    };
    StoredTransaction {
        amount: bank.amount,
        date: bank.date.or(lender.date),
        cleared: kept.cleared || absorbed.cleared,
        imported_id: held(&bank.imported_id).or_else(|| held(&lender.imported_id)),
        imported_payee: held(&bank.imported_payee).or_else(|| held(&lender.imported_payee)),
        raw_synced_data: held(&bank.raw_synced_data).or_else(|| held(&lender.raw_synced_data)),
        payee: held(&person.payee).or_else(|| held(&other.payee)),
        category: held(&person.category).or_else(|| held(&other.category)),
        notes: written(&person.notes).or_else(|| written(&other.notes)),
        schedule: held(&person.schedule).or_else(|| held(&other.schedule)),
        ..kept.clone()
    }
}
