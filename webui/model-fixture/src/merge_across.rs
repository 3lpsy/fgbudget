//! Merging the bank's own record of a transfer's other side into that side.
use crate::merges::MergeRow;
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, Transaction};

/// Whether `other` is a plain row in the account a transfer's other half lies in, with the
/// money going that half's way: a second record of it.
pub(super) fn is_counterpart(kept: &TxRow, other: &TxRow) -> bool {
    kept.peer_id.is_some()
        && other.peer_id.is_none()
        && other.splits.is_empty()
        && kept.transfer_account_id.as_deref() == Some(other.account_id.as_str())
        && (kept.amount < 0) != (other.amount < 0)
}

impl State {
    /// Merges a plain row into the other half of the transfer `kept`: that half takes the
    /// bank's mark and the row is gone, to come back on a split-apart of the transfer.
    pub(super) fn merge_counterpart(
        &mut self,
        kept: TxRow,
        absorbed: TxRow,
    ) -> Outcome<Transaction> {
        let (id, other_id) = (kept.id.clone(), absorbed.id.clone());
        let was_absorbed_imported = self.imported.remove(&other_id);
        self.transactions.retain(|row| row.id != other_id);
        let half = kept.peer_id.clone().unwrap_or_default();
        if let Some(half) = self.transactions.iter_mut().find(|row| row.id == half) {
            half.cleared |= absorbed.cleared;
        }
        self.merges.forget_apart(&id, &other_id);
        self.merges.standing.push(MergeRow {
            before: kept.clone(),
            written: kept,
            absorbed,
            was_kept_imported: self.imported.contains(&id),
            was_absorbed_imported,
        });
        self.transaction_by_id(&id).ok_or(BackendError::NotFound)
    }
}
