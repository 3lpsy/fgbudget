use serde::{Deserialize, Serialize};

use super::{Id, Transaction};

/// What two transactions become: one transaction, or the two halves of one transfer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeKind {
    #[default]
    Merge,
    Transfer,
}

/// The merges standing on a transaction. Absent on one nothing was merged into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Merged {
    /// How many transactions were merged into this one and not split apart since.
    pub count: u32,
    /// False while the transaction is reconciled or its account closed.
    pub can_split: bool,
    /// What the next split-apart undoes: a merge, or the link that made it half a transfer.
    #[serde(default)]
    pub kind: MergeKind,
}

/// The transaction to merge into the one the call names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeInput {
    pub other_id: Id,
}

/// The other side of a transfer, and the category for a crossing in or out of the budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmTransfer {
    pub account_id: Id,
    pub other_id: Option<Id>,
    pub category_id: Option<Id>,
}

/// Where a transaction came from, as far as the budget's log says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeSource {
    /// A bank or a file import brought it.
    Bank,
    /// An Actual client entered it: a phone or a desktop app.
    Phone,
    /// Entered through this server, or older than the budget's log.
    Manual,
}

impl MergeSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bank => "Bank",
            Self::Phone => "Phone",
            Self::Manual => "Manual",
        }
    }
}

/// A transaction that may be the same purchase as the one asked about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeCandidate {
    pub transaction: Transaction,
    pub source: MergeSource,
    /// 1 to 100; the list is sorted by it, highest first.
    pub score: u8,
    /// The difference between the two amounts, never negative.
    pub amount_off: i64,
    pub days_apart: u32,
    /// It lies in the other account of the transfer asked about.
    pub counterpart: bool,
    /// What the two would become, and so which call takes the pair.
    #[serde(default)]
    pub link: MergeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeCandidates {
    pub items: Vec<MergeCandidate>,
}

/// What a split-apart left: the transaction that came back and the one that had absorbed it,
/// `None` when that one was deleted since the merge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitApart {
    pub kept: Option<Transaction>,
    pub restored: Transaction,
}
