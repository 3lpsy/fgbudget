use fgbudget_merge::{Kind, MergeSummaries, summaries};
use fgbudget_orm::DbConnection;
use fgbudget_wire::{MergeKind, MergedData, TransactionData};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::errors::merge_error;
use fgbudget_handlers::lookup::Lookup;

pub(crate) fn kind_data(kind: Kind) -> MergeKind {
    match kind {
        Kind::Merge => MergeKind::Merge,
        Kind::Transfer => MergeKind::Transfer,
    }
}

/// Sets `merged` on the transactions that absorbed others. One read of the file's standing
/// merges, whatever the page's size.
pub(crate) async fn mark(
    db: &DbConnection,
    file_id: &str,
    lookup: &Lookup,
    rows: &mut [TransactionData],
    transfer_ids: &[Option<String>],
) -> Result<(), ApiError> {
    let found: MergeSummaries = summaries(db, file_id).await.map_err(merge_error)?;
    for (row, half) in rows.iter_mut().zip(transfer_ids) {
        let count = found.count(&row.id, half.as_deref());
        let is_open = lookup
            .accounts
            .get(&row.account_id)
            .is_some_and(|account| !account.closed);
        let kind = found.kind(&row.id, half.as_deref()).unwrap_or_default();
        row.merged = (count > 0).then_some(MergedData {
            count,
            can_split: !row.reconciled && is_open,
            kind: kind_data(kind),
        });
    }
    Ok(())
}
