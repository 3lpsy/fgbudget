use std::sync::Arc;

use chrono::Utc;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_orm::file;
use fgbudget_wire::{AcceptData, AcceptedData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{counts_data, inbox_of};

/// Takes the sure suggestion of each named item, skips the rest, and answers the counts after.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
    data: AcceptData,
) -> Result<ResponseData<AcceptedData>, ApiError> {
    let inbox = inbox_of(bridge)?;
    let accepted = inbox.accept(&file.id, &data.ids, Utc::now()).await;
    let accepted = accepted.map_err(inbox_error)?;
    let counts = inbox.counts(&file.id).await.map_err(inbox_error)?;
    Ok(ResponseData::from_data(AcceptedData {
        accepted,
        counts: counts_data(counts),
    }))
}
