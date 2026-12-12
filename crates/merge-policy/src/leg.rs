use fgbudget_changes::StoredTransaction;
use serde::{Deserialize, Serialize};

/// One whole transaction as a merge sees it: its row, the live parts of a split and the other
/// half of a transfer.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Leg {
    pub row: StoredTransaction,
    pub parts: Vec<StoredTransaction>,
    pub other_half: Option<StoredTransaction>,
}

/// Whether a bank reported the row: it carries an imported id.
pub(crate) fn is_bank(row: &StoredTransaction) -> bool {
    row.imported_id.as_deref().is_some_and(|id| !id.is_empty())
}

impl Leg {
    pub fn is_transfer(&self) -> bool {
        self.row.transfer_id.is_some() && self.other_half.is_some()
    }

    pub fn is_bank(&self) -> bool {
        is_bank(&self.row)
    }

    /// Every row the leg is made of.
    pub fn rows(&self) -> impl Iterator<Item = &StoredTransaction> {
        std::iter::once(&self.row)
            .chain(&self.parts)
            .chain(&self.other_half)
    }

    /// Whether a reconciliation locks any of its rows.
    pub fn is_locked(&self) -> bool {
        self.rows().any(|row| row.reconciled)
    }
}

/// Which of the two rows of a merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Kept,
    Absorbed,
}

/// Whose amount, date and bank identity the merged row takes: the one row a bank reported;
/// of two such rows the booked one; else the kept row.
pub fn bank_side(kept: &StoredTransaction, absorbed: &StoredTransaction) -> Side {
    match (is_bank(kept), is_bank(absorbed)) {
        (false, true) => Side::Absorbed,
        (true, true) if absorbed.cleared && !kept.cleared => Side::Absorbed,
        _ => Side::Kept,
    }
}
