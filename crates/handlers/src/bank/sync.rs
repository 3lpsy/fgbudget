use std::sync::Arc;

use chrono::Utc;
use fgbudget_orm::file;
use fgbudget_wire::{SyncRequestData, SyncRequestState};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::{RunRequest, WorkerControl, WorkerError};

use super::data::{disabled, wait_secs};

/// "Sync now": starts a run of the budget in the background and says at once what it did.
/// Inside the server's gap, or past a connection's day of requests, nothing starts, so a
/// household stays under the bridge's daily limit.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
) -> Result<ResponseData<SyncRequestData>, ApiError> {
    let worker = bridge.filter(|worker| worker.bank().is_some());
    let worker = worker.ok_or_else(disabled)?;
    let requested = match worker.request_run(&file.id, Utc::now()).await {
        Ok(requested) => requested,
        Err(WorkerError::NotFound) => return Err(ApiError::not_found("Budget not found")),
        Err(WorkerError::Query(error)) => return Err(error.into()),
        Err(error) => {
            tracing::error!(%error, "a sync could not be requested");
            return Err(ApiError::panic("Internal server error"));
        }
    };
    let (state, retry_after_secs) = match requested {
        RunRequest::Started => (SyncRequestState::Started, None),
        RunRequest::Running => (SyncRequestState::Running, None),
        RunRequest::Waiting(wait) => (SyncRequestState::Waiting, Some(wait_secs(wait))),
    };
    Ok(ResponseData::from_data(SyncRequestData {
        state,
        retry_after_secs,
    }))
}
