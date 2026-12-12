use fgbudget_orm::inbox_item::RESOLUTION_REJECT_RECEIPT;

/// One part of a split a person confirmed from a receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitInput {
    pub category_id: Option<String>,
    /// Minor units with the transaction's sign: the parts add up to its amount exactly.
    pub amount: i64,
    pub notes: Option<String>,
}

/// A person's answer to one inbox item (`docs/internal/API.md`, `Resolution`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// File the transaction under a category; `always` also makes a rule for its payee.
    Categorize {
        category_id: String,
        always: bool,
    },
    /// Split the transaction as the receipt's lines say.
    SplitByReceipt {
        splits: Vec<SplitInput>,
    },
    /// Leave the transaction whole, under a category or none.
    KeepWhole {
        category_id: Option<String>,
    },
    /// The receipt is not this transaction's.
    RejectReceipt,
    /// Both are one purchase: keep the bank's, with what the entered one said. Of a proposed
    /// transfer: link the two as its halves.
    Merge,
    KeepBoth,
}

impl Resolution {
    /// The word stored as the item's resolution.
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::Categorize { always: true, .. } => "always",
            Self::Categorize { .. } => "categorize",
            Self::SplitByReceipt { .. } => "split_by_receipt",
            Self::KeepWhole { .. } => "keep_whole",
            Self::RejectReceipt => RESOLUTION_REJECT_RECEIPT,
            Self::Merge => "merge",
            Self::KeepBoth => "keep_both",
        }
    }
}
