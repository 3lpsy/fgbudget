use fgbudget_rules::{Slot, World, is_js_space};

use super::payee::resolve;
use super::title::title_case;
use crate::error::ImportError;
use crate::options::PayeeNames;
use crate::rows::{Batch, Incoming, Prepared};

fn trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

/// Upstream's `normalizeTransactions`: what a file or API import does to each row before rules.
pub fn normalize_file(
    rows: &[Incoming],
    account: &str,
    names: PayeeNames,
    world: &mut World,
) -> Result<Batch, ImportError> {
    let mut batch = Batch::default();
    for (source, row) in rows.iter().enumerate() {
        let mut t = row.transaction.clone();
        if t.date.value().is_none() {
            return Err(ImportError::DateRequired { row: source });
        }
        let mut subtransactions = std::mem::take(&mut t.subtransactions);
        for child in &mut subtransactions {
            child.account = Slot::Value(account.to_owned());
        }
        // A name of nothing but white space is no name; an empty or missing one stays as given.
        let mut name = std::mem::take(&mut t.payee_name);
        if let Some(given) = name.truthy() {
            name = match trim(given) {
                "" => Slot::Null,
                trimmed if names == PayeeNames::TitleCase => Slot::Value(title_case(trimmed)),
                trimmed => Slot::Value(trimmed.to_owned()),
            };
        }
        t.imported_payee = match t.imported_payee.truthy().or(name.truthy()) {
            Some(text) => Slot::Value(trim(text).to_owned()),
            None => name.clone(),
        };
        t.account = Slot::Value(account.to_owned());
        t.payee = resolve(&t.payee, name.truthy(), &mut batch.pending_payees, world);
        if t.category.is_absent() {
            t.category = Slot::Null;
        }
        batch.rows.push(Prepared {
            source,
            transaction: t,
            subtransactions,
            imported_id: row.imported_id.clone(),
            raw_synced_data: row.raw_synced_data.clone(),
            force_add: row.force_add,
        });
    }
    Ok(batch)
}
