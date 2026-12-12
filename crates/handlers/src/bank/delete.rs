use std::sync::Arc;

use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, bank_of, ensure_manager};

/// Forgets a connection, its access and its links. What it imported stays.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    bank.disconnect(&file.id, id).await.map_err(bank_error)?;
    Ok(ResponseData::from_data(()))
}
