use std::sync::Arc;

use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, bank_of, ensure_manager};

/// Stops feeding a budget account. Its transactions stay.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
    external_id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    let unlinked = bank.unlink_account(&file.id, id, external_id).await;
    unlinked.map_err(bank_error)?;
    Ok(ResponseData::from_data(()))
}
