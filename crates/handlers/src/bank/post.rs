use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire::{BankConnectionData, BankTokenData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, bank_of, connection_data, ensure_manager};

/// Claims a setup token and keeps the access it yields. The token is used here and nowhere
/// else: it is not logged, stored or answered.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    data: BankTokenData,
) -> Result<ResponseData<BankConnectionData>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    let now = Utc::now();
    let connected = bank.connect(&file.id, &data.setup_token, now).await;
    let view = connected.map_err(bank_error)?;
    let usage = bank.request_usage(&view.id, now).await;
    let usage = usage.map_err(bank_error)?;
    Ok(ResponseData::from_data(connection_data(view, usage)))
}
