use std::sync::Arc;

use fgbudget_orm::file;
use fgbudget_wire::BankConnectionsData;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, connection_data, with_usage};

/// The budget's connections, oldest first. A server without bank sync has none and says so.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    file: &file::Model,
) -> Result<ResponseData<BankConnectionsData>, ApiError> {
    let Some(bank) = bridge.and_then(|worker| worker.bank()) else {
        return Ok(ResponseData::from_data(BankConnectionsData {
            enabled: false,
            connections: Vec::new(),
        }));
    };
    let views = bank.connections(&file.id).await.map_err(bank_error)?;
    let used = with_usage(bank, views).await?;
    Ok(ResponseData::from_data(BankConnectionsData {
        enabled: true,
        connections: used
            .into_iter()
            .map(|(view, usage)| connection_data(view, usage))
            .collect(),
    }))
}
