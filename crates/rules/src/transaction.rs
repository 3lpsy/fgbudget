use serde::{Deserialize, Serialize};

use crate::Slot;

/// Upstream's `SplitTransactionError`: what the children of a split fall short of the parent by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitError {
    pub difference: i64,
}

/// The fields of a transaction that rules read or write, in upstream's public names. Amounts are
/// integers in the currency's minor unit.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Transaction {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub account: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub date: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub amount: Slot<i64>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub payee: Slot<String>,
    /// Working field: filled from `payee` before rules run and removed when they finish.
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub payee_name: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub imported_payee: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub notes: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub category: Slot<String>,
    /// Working field: the group of `category`, kept current between rules and removed at the end.
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub category_group: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub cleared: Slot<bool>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub reconciled: Slot<bool>,
    /// Not a column. Upstream never fills it when rules run, so only a rule's own `set` does.
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub transfer: Slot<bool>,
    /// Not a column, like `transfer`.
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub parent: Slot<bool>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub schedule: Slot<String>,
    #[serde(skip_serializing_if = "Slot::is_absent")]
    pub starting_balance_flag: Slot<bool>,
    /// Upstream's float column; children of a new split count down from -1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_order: Option<f64>,
    /// Set by `delete-transaction`. Import does not add such a transaction.
    pub tombstone: bool,
    pub is_parent: bool,
    pub is_child: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<SplitError>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtransactions: Vec<Transaction>,
}

impl Transaction {
    /// Upstream's `num`: a missing or null amount counts as zero.
    pub(crate) fn amount_or_zero(&self) -> i64 {
        self.amount.value().copied().unwrap_or(0)
    }
}
