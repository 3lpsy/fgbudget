use chrono::{DateTime, NaiveDate};

use crate::{Account, MappingError, Transaction};

/// A bank transaction with nothing of SimpleFIN left in it, ready for the import step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankTransaction {
    /// The bank's id of the account, which a budget account is linked to.
    pub account_external_id: String,
    /// The bank's id of the transaction: the key the import deduplicates on.
    pub imported_id: String,
    /// The UTC day it posted or, while pending, happened.
    pub date: NaiveDate,
    /// Positive is money into the account.
    pub amount_minor: i64,
    /// The payee as the bank wrote it; empty when the bank sent no text at all.
    pub payee: String,
    pub notes: Option<String>,
    /// Not posted yet: the amount, the date and even the id may still change.
    pub is_pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappingOptions {
    /// Decimal places of the minor unit. A budget file counts hundredths, so 2.
    pub minor_unit_digits: u8,
}

impl Default for MappingOptions {
    fn default() -> Self {
        Self {
            minor_unit_digits: 2,
        }
    }
}

/// Every transaction of an account, in the server's order. One that cannot be mapped refuses
/// the account: importing around a hole would leave the balance silently wrong.
pub fn map_account(
    account: &Account,
    options: MappingOptions,
) -> Result<Vec<BankTransaction>, MappingError> {
    account
        .transactions
        .iter()
        .map(|transaction| map_transaction(&account.id, transaction, options))
        .collect()
}

/// The field choices are upstream Actual's: the date is `posted`, or `transacted_at` while
/// pending; the payee is `payee`; the notes are `description`; the id is the imported id.
pub fn map_transaction(
    account_id: &str,
    transaction: &Transaction,
    options: MappingOptions,
) -> Result<BankTransaction, MappingError> {
    if transaction.id.trim().is_empty() {
        return Err(MappingError::NoId);
    }
    let is_pending = transaction.is_pending();
    let description = transaction.description.trim();
    // The specification has no payee field, so a server may send only the description.
    let payee = match transaction.payee.as_deref().map(str::trim) {
        Some(payee) if !payee.is_empty() => payee,
        _ => description,
    };
    Ok(BankTransaction {
        account_external_id: account_id.to_owned(),
        imported_id: transaction.id.clone(),
        date: date(transaction, is_pending)?,
        amount_minor: transaction.amount.minor_units(options.minor_unit_digits)?,
        payee: payee.to_owned(),
        notes: (!description.is_empty()).then(|| description.to_owned()),
        is_pending,
    })
}

// A pending transaction's `posted` may be 0 and a posted one may lack `transacted_at`, so each
// falls back to the other before the transaction is refused.
fn date(transaction: &Transaction, is_pending: bool) -> Result<NaiveDate, MappingError> {
    let transacted = transaction.transacted_at.filter(|seconds| *seconds > 0);
    let posted = Some(transaction.posted).filter(|seconds| *seconds > 0);
    let seconds = if is_pending {
        transacted.or(posted)
    } else {
        posted.or(transacted)
    };
    seconds
        .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
        .map(|time| time.date_naive())
        .ok_or(MappingError::NoDate)
}
