use fgbudget_actual_queries::Date;
use fgbudget_changes::{create_payee, ensure_values, new_id};
use fgbudget_sync_core::Change;
use fgbudget_wire::TransactionStoreData;
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;

const MIN_PARTS: usize = 2;

/// An entered transaction, checked against the budget before anything is written.
pub struct Entry {
    pub date: Date,
    /// The payee to store: a person's payee, or the transfer payee of the other account.
    pub payee: Option<String>,
    /// The payee to make first, when the typed name is new.
    pub new_payee: Vec<Change>,
    pub notes: Option<String>,
}

fn ensure_shape(data: &TransactionStoreData) -> Result<(), ApiError> {
    let is_split = !data.splits.is_empty();
    if let Some(other) = &data.transfer_account_id {
        if *other == data.account_id {
            return Err(ApiError::invalid("A transfer goes to another account"));
        }
        // A category stays only on a transfer that leaves the budget; the change drops any other.
        if !data.payee_name.trim().is_empty() || is_split {
            return Err(ApiError::invalid("A transfer has no payee or splits"));
        }
    }
    if is_split {
        if data.splits.len() < MIN_PARTS || data.category_id.is_some() {
            return Err(ApiError::invalid(
                "A split has two or more parts and no category of its own",
            ));
        }
        let mut amounts = data.splits.iter().map(|part| part.amount);
        let total = amounts.try_fold(0_i64, i64::checked_add);
        if total != Some(data.amount) {
            return Err(ApiError::invalid(
                "The parts of a split add up to its amount",
            ));
        }
    }
    Ok(())
}

fn ensure_known(data: &TransactionStoreData, lookup: &Lookup) -> Result<(), ApiError> {
    if !lookup.accounts.contains_key(&data.account_id) {
        return Err(ApiError::not_found("Account not found"));
    }
    let parts = data.splits.iter().map(|part| &part.category_id);
    for category in parts.chain([&data.category_id]).flatten() {
        if !lookup.categories.contains_key(category) {
            return Err(ApiError::not_found("Category not found"));
        }
    }
    Ok(())
}

/// Checks the input on its own and against the budget, and works out its payee.
pub fn entry(data: &TransactionStoreData, lookup: &Lookup) -> Result<Entry, ApiError> {
    let date = data.date.parse::<Date>();
    let date = date.map_err(|_| ApiError::invalid("A date is written YYYY-MM-DD"))?;
    ensure_shape(data)?;
    ensure_known(data, lookup)?;
    // Before the payee below is made: a refused transaction must leave nothing behind.
    let parts = data.splits.iter();
    let amounts: Vec<i64> = parts
        .clone()
        .map(|part| part.amount)
        .chain([data.amount])
        .collect();
    let noted: Vec<Option<&str>> = parts
        .map(|part| part.notes.as_str())
        .chain([data.notes.as_str()])
        .map(Some)
        .collect();
    ensure_values(date, &amounts, &noted).map_err(change_error)?;
    let name = data.payee_name.trim();
    let mut new_payee = Vec::new();
    let payee = if let Some(other) = &data.transfer_account_id {
        let payee = lookup.transfer_payee(other);
        let payee = payee.ok_or_else(|| ApiError::not_found("Account not found"))?;
        Some(payee.id.clone())
    } else if name.is_empty() {
        None
    } else if let Some(payee) = lookup.payee_named(name) {
        Some(payee.id.clone())
    } else {
        let id = new_id();
        new_payee = create_payee(&id, name).map_err(change_error)?;
        Some(id)
    };
    Ok(Entry {
        date,
        payee,
        new_payee,
        notes: notes(&data.notes),
    })
}

/// Notes as stored: none for empty.
pub(crate) fn notes(text: &str) -> Option<String> {
    Some(text.to_owned()).filter(|notes| !notes.is_empty())
}
