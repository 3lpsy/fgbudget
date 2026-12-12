use fgbudget_rules::Transaction;
use serde::{Deserialize, Serialize};

use crate::matching::MatchKind;
use crate::rows::NewPayee;

/// The columns upstream writes on a matched transaction. Every one is written, changed or not;
/// the amount never is, except by fgbudget's manual-match pass.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Update {
    pub imported_id: Option<String>,
    pub payee: Option<String>,
    pub category: Option<String>,
    pub imported_payee: Option<String>,
    pub notes: Option<String>,
    pub cleared: bool,
    pub raw_synced_data: Option<String>,
    /// Set only when dates are updated and the incoming row has one.
    pub date: Option<String>,
    /// Set only by a manual match or a settled pending row whose amounts differ: the bank's
    /// amount.
    pub amount: Option<i64>,
}

/// What a split parent's update passes on to each of its children.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChildUpdate {
    pub id: String,
    pub cleared: Option<bool>,
    pub date: Option<String>,
}

/// What to do with one incoming row.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Insert `transaction`, then `subtransactions`. `sort_index` is the transaction's place
    /// among everything the plan adds, splits included: a transaction without a `sort_order`
    /// gets the time of the import in milliseconds minus 1024 times this.
    Add {
        transaction: Box<Transaction>,
        subtransactions: Vec<Transaction>,
        imported_id: Option<String>,
        raw_synced_data: Option<String>,
        sort_index: usize,
    },
    Update {
        id: String,
        kind: MatchKind,
        fields: Update,
        children: Vec<ChildUpdate>,
        /// Final bank details on the first booking of a pending row with the same imported ID.
        booked: Option<Box<Transaction>>,
    },
    /// Matched, and every column already holds what the update would write.
    Unchanged { id: String, kind: MatchKind },
    /// Matched a reconciled transaction, which imports never touch.
    Locked { id: String, kind: MatchKind },
    /// Unmatched, and a rule deleted it: nothing is added.
    Dropped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Position of the row in the batch as it was given.
    pub source: usize,
    pub decision: Decision,
}

/// The whole import, decided and not yet applied. One entry per normalized row, in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub entries: Vec<Entry>,
    /// Payees to insert before the transactions: the pending ones some entry uses.
    pub new_payees: Vec<NewPayee>,
}
