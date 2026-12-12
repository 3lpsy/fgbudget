use chrono::{DateTime, Utc};
use fgbudget_bank_sync::{BankSyncError, RangeInput, RangeSync};
use fgbudget_inbox::DuplicatePair;

use crate::{Worker, WorkerError};

impl Worker {
    /// A person's sync of a named span of days on one connection, then the possible
    /// duplicates it found, opened in the inbox as a run opens them. Busy while a run of the
    /// budget is in flight. Returns what the sync did and how many duplicates opened.
    pub async fn sync_bank_range(
        &self,
        file_id: &str,
        connection_id: &str,
        input: RangeInput,
        at: DateTime<Utc>,
    ) -> Result<(RangeSync, u32), WorkerError> {
        let bank = self.services.bank.as_ref().ok_or(WorkerError::NotFound)?;
        let _running = self.begin(file_id).ok_or(BankSyncError::Busy)?;
        let ranged = bank.sync_range(file_id, connection_id, input, at).await?;
        let near = ranged.summary.near_misses.iter();
        let pairs: Vec<DuplicatePair> = near
            .map(|near| DuplicatePair {
                bank_transaction: near.bank_transaction.clone(),
                entered_transaction: near.entered_transaction.clone(),
                is_transfer: near.is_transfer,
            })
            .collect();
        if pairs.is_empty() {
            return Ok((ranged, 0));
        }
        let opened = self.services.inbox.open_duplicates(file_id, &pairs, at);
        match opened.await {
            Ok(opened) => Ok((ranged, opened)),
            // The rows are in: a duplicate that could not be filed is found by the next run.
            Err(error) => {
                tracing::error!(%error, "the duplicates of a range sync could not be filed");
                Ok((ranged, 0))
            }
        }
    }
}
