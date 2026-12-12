use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire::BankTokenData;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, bank_of, ensure_manager};

/// Gives a connection the access of a new setup token. Its links stay.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
    data: BankTokenData,
) -> Result<ResponseData<()>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    let linked = bank.reconnect(&file.id, id, &data.setup_token, Utc::now());
    linked.await.map_err(bank_error)?;
    Ok(ResponseData::from_data(()))
}
