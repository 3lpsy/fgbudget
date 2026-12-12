use serde::{Deserialize, Serialize};

use super::{Id, MergeKind, SplitInput, Transaction};

/// How sure the local model is of a suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub category_id: Id,
    pub category_name: String,
    pub confidence: Confidence,
    /// Why, in a few words: `9 of the last 10`.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptLine {
    pub description: String,
    /// Positive: what the line cost.
    pub amount: i64,
    pub category_id: Option<Id>,
    pub category_name: Option<String>,
}

/// An emailed receipt the server matched to a transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub merchant: String,
    /// The merchant's own name for the order, when the receipt had one: `order 4471`.
    pub reference: Option<String>,
    pub lines: Vec<ReceiptLine>,
    /// Shipping, tax and fees: positive, shared across the lines when the receipt is split.
    pub extra: i64,
    pub total: i64,
}

/// What an inbox item asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InboxKind {
    /// A transaction without a category, and the model's guess if it has one.
    Categorize { suggestion: Option<Suggestion> },
    /// A receipt whose lines can split the transaction.
    Receipt { receipt: Receipt },
    /// A second transaction that looks like the same purchase.
    Duplicate {
        other: Box<Transaction>,
        entered_by: Option<String>,
        /// `Transfer`: the two are offered as the halves of one transfer, not as one purchase.
        #[serde(default)]
        link: MergeKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: Id,
    pub transaction: Transaction,
    #[serde(flatten)]
    pub kind: InboxKind,
}

impl InboxItem {
    /// A suggestion sure enough to accept in a batch.
    pub fn sure_suggestion(&self) -> Option<&Suggestion> {
        match &self.kind {
            InboxKind::Categorize {
                suggestion: Some(suggestion),
            } if suggestion.confidence == Confidence::High => Some(suggestion),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxCounts {
    pub total: u32,
    pub categorize: u32,
    pub receipts: u32,
    pub duplicates: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inbox {
    /// False when nothing on this server fills the inbox: no worker and no bank sync.
    pub enabled: bool,
    pub counts: InboxCounts,
    pub items: Vec<InboxItem>,
}

/// The answer to one inbox item. Each fits one `InboxKind`; the server refuses a mismatch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Resolution {
    /// Give the transaction this category. `always` also makes a rule for its payee.
    Categorize {
        category_id: Id,
        always: bool,
    },
    /// Split the transaction by the receipt. The parts sum to the transaction's amount.
    SplitByReceipt {
        splits: Vec<SplitInput>,
    },
    /// The receipt is right but the transaction stays whole, in one category.
    KeepWhole {
        category_id: Option<Id>,
    },
    /// The receipt belongs to some other purchase.
    RejectReceipt,
    /// The two are one purchase: keep the bank's, with the entered one's category and notes.
    Merge,
    KeepBoth,
}

/// How many suggestions a batch accepted, and the counts after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accepted {
    pub accepted: u32,
    pub counts: InboxCounts,
}
