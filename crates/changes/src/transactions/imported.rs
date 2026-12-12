use fgbudget_sync_core::Change;

use crate::base::{ChangeError, Columns, ensure_id, text, update};

const TABLE: &str = "transactions";
const MAX_IMPORTED_CHARS: usize = 512;
const MAX_RAW_BYTES: usize = 64 * 1024;

/// What an import records on a transaction beside the fields a person edits. `None` leaves a
/// column as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Imported {
    /// The bank's id of the transaction: `financial_id`.
    pub imported_id: Option<String>,
    /// The payee as the bank wrote it: `imported_description`.
    pub imported_payee: Option<String>,
    /// The provider's object as JSON text.
    pub raw_synced_data: Option<String>,
}

/// The import columns upstream's `reconcileTransactions` writes on a matched or added
/// transaction. It reads nothing, so the row may be one the same batch adds. Rows: one update
/// of the columns given, or nothing when none is.
pub fn set_imported(id: &str, imported: &Imported) -> Result<Vec<Change>, ChangeError> {
    ensure_id(id)?;
    for value in [&imported.imported_id, &imported.imported_payee] {
        let is_valid = value
            .as_deref()
            .is_none_or(|v| !v.is_empty() && v.chars().count() <= MAX_IMPORTED_CHARS);
        if !is_valid {
            return Err(ChangeError::Invalid(
                "imported values must be 1 to 512 characters",
            ));
        }
    }
    if imported
        .raw_synced_data
        .as_deref()
        .is_some_and(|raw| raw.len() > MAX_RAW_BYTES)
    {
        return Err(ChangeError::Invalid(
            "raw synced data must be at most 65536 bytes",
        ));
    }
    let given = [
        ("financial_id", &imported.imported_id),
        ("imported_description", &imported.imported_payee),
        ("raw_synced_data", &imported.raw_synced_data),
    ];
    let columns: Columns = given
        .into_iter()
        .filter_map(|(column, value)| Some((column, text(value.as_deref()?))))
        .collect();
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![update(TABLE, id, columns)])
}
