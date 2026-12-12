use std::sync::Arc;

use fgbudget_handlers::errors::inbox_error;
use fgbudget_orm::file;
use fgbudget_wire::InboxCountsData;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::counts_data;

/// The counts alone, from the stored items. Zero on a server built without an inbox.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
) -> Result<ResponseData<InboxCountsData>, ApiError> {
    let Some(worker) = bridge else {
        return Ok(ResponseData::from_data(InboxCountsData::default()));
    };
    let counts = worker.inbox().counts(&file.id).await;
    Ok(ResponseData::from_data(counts_data(
        counts.map_err(inbox_error)?,
    )))
}
