use std::sync::Arc;

use chrono::Utc;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::errors::inbox_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::{InboxCountsData, InboxData};
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{counts_data, item_data};

/// Every waiting item, newest first. `enabled` says whether anything on this server fills
/// the inbox; items from before it was switched off are listed all the same.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    scope: &BudgetScope,
) -> Result<ResponseData<InboxData>, ApiError> {
    let Some(worker) = bridge else {
        return Ok(ResponseData::from_data(InboxData {
            enabled: false,
            counts: InboxCountsData::default(),
            items: Vec::new(),
        }));
    };
    let features = worker.features();
    // The inbox takes the budget itself, so it is read before this request opens it.
    let listed = worker.inbox().inbox(&scope.file().id, Utc::now()).await;
    let view = listed.map_err(inbox_error)?;
    let mut budget = scope.read().await?;
    let lookup = Lookup::load(budget.db().await?).await?;
    Ok(ResponseData::from_data(InboxData {
        enabled: features.worker || features.bank_sync,
        counts: counts_data(view.counts),
        items: view
            .items
            .into_iter()
            .map(|item| item_data(item, &lookup))
            .collect(),
    }))
}
