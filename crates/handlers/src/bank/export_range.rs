use std::sync::Arc;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::file;
use fgbudget_wire::{BankRangeExportData, BankRangeExportInputData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_of, ensure_manager};
use super::range::{range_error, range_input, returned_data};

/// "Export range": what the bridge returns for a named span of days, as a CSV, before any
/// import logic. Nothing reaches the budget. It spends the connection's requests and shows
/// accounts as the bank names them, so it is the manager's.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    id: &str,
    data: BankRangeExportInputData,
) -> Result<ResponseData<BankRangeExportData>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    let input = range_input(&data.from, &data.to, data.account_ids)?;
    let now = Utc::now();
    let asked = bank.export_range(&file.id, id, input, data.include_pending, now);
    let export = asked.await.map_err(|error| range_error(error, now))?;
    Ok(ResponseData::from_data(BankRangeExportData {
        file_name: format!("simplefin-{}-to-{}.csv", data.from, data.to),
        from: data.from,
        to: data.to,
        include_pending: export.include_pending,
        accounts: export.returned.into_iter().map(returned_data).collect(),
        csv: export.csv,
        notices: export.notices,
    }))
}
