use fgbudget_actual_orm::transaction;
use serde::{Deserialize, Serialize};

/// One `transactions` row as stored, deleted or not: the columns a merge reads, records and
/// writes back. `date` is `YYYYMMDD`, `payee` the `description` column, amounts minor units.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredTransaction {
    pub id: String,
    pub account: Option<String>,
    pub date: Option<i64>,
    pub amount: i64,
    pub payee: Option<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
    pub cleared: bool,
    pub reconciled: bool,
    pub imported_id: Option<String>,
    pub imported_payee: Option<String>,
    pub raw_synced_data: Option<String>,
    /// The other half of a transfer.
    pub transfer_id: Option<String>,
    pub is_parent: bool,
    pub is_child: bool,
    pub parent_id: Option<String>,
    pub sort_order: Option<f64>,
    pub schedule: Option<String>,
    pub starting_balance_flag: bool,
    /// Upstream's marker on a split whose parts do not add up, as JSON text.
    pub error: Option<String>,
    pub tombstone: bool,
}

impl StoredTransaction {
    pub(crate) fn of(row: &transaction::Model) -> Self {
        Self {
            id: row.id.clone(),
            account: row.acct.clone(),
            date: row.date,
            amount: row.amount.unwrap_or_default(),
            payee: row.description.clone(),
            category: row.category.clone(),
            notes: row.notes.clone(),
            cleared: row.cleared == Some(1),
            reconciled: row.reconciled == Some(1),
            imported_id: row.financial_id.clone(),
            imported_payee: row.imported_description.clone(),
            raw_synced_data: row.raw_synced_data.clone(),
            transfer_id: row.transferred_id.clone(),
            is_parent: row.is_parent == Some(1),
            is_child: row.is_child == Some(1),
            parent_id: row.parent_id.clone(),
            sort_order: row.sort_order,
            schedule: row.schedule.clone(),
            starting_balance_flag: row.starting_balance_flag == Some(1),
            error: row.error.clone(),
            // Upstream reads a missing tombstone as deleted nowhere; a stored row has one.
            tombstone: row.tombstone == Some(1),
        }
    }
}
