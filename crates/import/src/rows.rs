use fgbudget_rules::Transaction;
use serde::{Deserialize, Serialize};

/// One row of a file or API import: upstream's `ImportTransactionEntity`. In `transaction`,
/// `payee_name` is the name to find or create a payee by, and `account` is ignored.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Incoming {
    #[serde(flatten)]
    pub transaction: Transaction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imported_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_synced_data: Option<String>,
    /// Upstream's `forceAddTransaction`: add the row even when it matches.
    #[serde(rename = "forceAddTransaction")]
    pub force_add: bool,
}

/// One transaction a bank reported, with the provider's field mapping already applied.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BankRow {
    pub booked: bool,
    /// Minor units; the caller converts the provider's decimal.
    pub amount: i64,
    pub date: Option<String>,
    pub payee_name: Option<String>,
    pub notes: Option<String>,
    pub category: Option<String>,
    pub imported_payee: Option<String>,
    pub transaction_id: Option<String>,
    pub internal_transaction_id: Option<String>,
    /// The provider's account id, part of the imported id of a booked row that has none.
    pub provider_account: Option<String>,
    /// The JSON of the provider's object, stored as it is.
    pub raw_synced_data: String,
}

/// A row after normalization: the transaction rules run on, and what rides along untouched.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    /// Position in the batch as it was given.
    pub source: usize,
    pub transaction: Transaction,
    /// Splits the row came with. Splits a rule makes replace them.
    pub subtransactions: Vec<Transaction>,
    pub imported_id: Option<String>,
    pub raw_synced_data: Option<String>,
    pub force_add: bool,
}

/// A payee to insert: one a name in the batch needs and no existing payee has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPayee {
    pub id: String,
    pub name: String,
}

/// A normalized batch. A pending payee is inserted only if the plan ends up using it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Batch {
    pub rows: Vec<Prepared>,
    pub pending_payees: Vec<NewPayee>,
}

/// A transaction already in the account, as `v_transactions` shows it: payee and category
/// mapped, and null when deleted. Rows are given in that view's order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Existing {
    pub id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub amount: i64,
    pub payee: Option<String>,
    pub category: Option<String>,
    pub notes: Option<String>,
    pub imported_id: Option<String>,
    pub imported_payee: Option<String>,
    pub cleared: bool,
    pub reconciled: bool,
    pub is_parent: bool,
    pub is_child: bool,
    /// A deleted row. Only an imported id can match it, and only when deleted rows are not
    /// imported again.
    pub tombstone: bool,
    pub raw_synced_data: Option<String>,
    /// Ids of the splits of a parent.
    pub children: Vec<String>,
    pub is_transfer: bool,
    /// Imported while the bank had not booked it, and not settled since. On a deleted row:
    /// the caller deleted it as dropped by the bank and brings it back when it is matched.
    pub held: bool,
}
