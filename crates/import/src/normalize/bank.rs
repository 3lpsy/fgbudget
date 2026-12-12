use std::collections::HashSet;

use fgbudget_rules::{Slot, Transaction, World, is_js_space};

use super::payee::resolve;
use crate::error::ImportError;
use crate::options::BankOptions;
use crate::rows::{BankRow, Batch, Prepared};

fn truthy(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.is_empty())
}

/// Upstream's `normalizeBankSyncTransactions`. `live_categories` are the ids of the categories
/// that are not deleted; a row naming any other category loses it.
pub fn normalize_bank(
    rows: &[BankRow],
    account: &str,
    options: &BankOptions,
    live_categories: &HashSet<String>,
    world: &mut World,
) -> Result<Batch, ImportError> {
    let mut batch = Batch::default();
    for (source, row) in rows.iter().enumerate() {
        if !options.import_pending && !row.booked {
            continue;
        }
        let date = row
            .date
            .clone()
            .ok_or(ImportError::DateRequired { row: source })?;
        let name = row
            .payee_name
            .as_deref()
            .ok_or(ImportError::PayeeNameRequired { row: source })?;
        let imported_payee = truthy(&row.imported_payee).unwrap_or(name);
        // A booked row without the bank's id gets one from the provider's internal id.
        let imported_id = match (
            truthy(&row.transaction_id),
            truthy(&row.internal_transaction_id),
        ) {
            (None, Some(internal)) if row.booked => Some(format!(
                "{}-{internal}",
                row.provider_account.as_deref().unwrap_or("undefined")
            )),
            _ => row.transaction_id.clone(),
        };
        // A `#` would start a tag, so each one is doubled.
        let notes = truthy(&row.notes)
            .filter(|_| options.import_notes)
            .map(|notes| notes.trim_matches(is_js_space).replace('#', "##"));
        let category = row
            .category
            .clone()
            .filter(|id| live_categories.contains(id));
        let transaction = Transaction {
            amount: Slot::Value(row.amount),
            // With an empty name there is no payee at all, not a null one.
            payee: resolve(&Slot::Absent, Some(name), &mut batch.pending_payees, world),
            account: Slot::Value(account.to_owned()),
            date: Slot::Value(date),
            notes: notes.into(),
            category: category.into(),
            imported_payee: Slot::Value(imported_payee.trim_matches(is_js_space).to_owned()),
            cleared: Slot::Value(row.booked),
            ..Transaction::default()
        };
        batch.rows.push(Prepared {
            source,
            transaction,
            subtransactions: Vec::new(),
            imported_id,
            raw_synced_data: Some(row.raw_synced_data.clone()),
            force_add: false,
        });
    }
    Ok(batch)
}
