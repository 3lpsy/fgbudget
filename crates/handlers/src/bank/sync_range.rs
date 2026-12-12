use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire::{BankRangeAccountData, BankRangeData, BankRangeSyncData, BankSkipData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::{WorkerControl, WorkerError};

use super::data::{disabled, ensure_manager};
use super::range::{range_error, range_input, returned_data};

/// "Sync range": asks one connection for a named span of days and imports it as a sync
/// does. It spends the connection's requests, so it is the manager's, and it waits for the
/// answer: the result says what the bridge returned and what the import did with it.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
    data: BankRangeData,
) -> Result<ResponseData<BankRangeSyncData>, ApiError> {
    ensure_manager(actor, file)?;
    let worker = bridge.filter(|worker| worker.bank().is_some());
    let worker = worker.ok_or_else(disabled)?;
    let input = range_input(&data.from, &data.to, data.account_ids)?;
    let now = Utc::now();
    let synced = worker.sync_bank_range(&file.id, id, input, now).await;
    let synced = match synced {
        Ok(done) => done,
        Err(WorkerError::Bank(error)) => return Err(range_error(error, now)),
        Err(WorkerError::NotFound) => return Err(ApiError::not_found("Budget not found")),
        Err(WorkerError::Query(error)) => return Err(error.into()),
        Err(error) => {
            tracing::error!(%error, "a range sync could not be run");
            return Err(ApiError::panic("Internal server error"));
        }
    };
    let accounts = synced
        .accounts
        .into_iter()
        .map(|account| BankRangeAccountData {
            returned: returned_data(account.returned),
            added: account.added,
            updated: account.updated,
            unchanged: account.unchanged,
            skipped: account.skipped,
            skipped_reasons: account
                .skips
                .into_iter()
                .map(|(reason, count)| BankSkipData {
                    reason: reason.to_owned(),
                    count,
                })
                .collect(),
            imported: account.is_imported,
        });
    Ok(ResponseData::from_data(BankRangeSyncData {
        from: data.from,
        to: data.to,
        accounts: accounts.collect(),
        transfers: synced.transfers,
        duplicates: synced.duplicates,
        notices: synced.notices,
    }))
}
