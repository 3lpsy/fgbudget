use std::sync::Arc;

use chrono::{NaiveDate, Utc};
use fgbudget_auth::Actor;
use fgbudget_bank_sync_api::LinkInput;
use fgbudget_orm::file;
use fgbudget_wire::BankLinkPutData;
use fgbudget_wire_meta::{ApiError, ResponseData};
use fgbudget_worker_api::WorkerControl;

use super::data::{bank_error, bank_of, ensure_manager};

/// Links one of the bank's accounts to a budget account, or moves its link.
pub async fn handle(
    bridge: Option<&Arc<dyn WorkerControl>>,
    actor: &Actor,
    file: &file::Model,
    (id, external_id): (&str, String),
    data: BankLinkPutData,
) -> Result<ResponseData<()>, ApiError> {
    ensure_manager(actor, file)?;
    let bank = bank_of(bridge)?;
    let start = data.sync_start.as_deref();
    let start = start.map(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d"));
    let sync_start = start
        .transpose()
        .map_err(|_| ApiError::invalid("A date is written YYYY-MM-DD"))?;
    let input = LinkInput {
        external_id,
        external_name: data.external_name.trim().to_owned(),
        account_id: data.account_id,
        sync_start,
    };
    let linked = bank.link_account(&file.id, id, input, Utc::now()).await;
    linked.map_err(bank_error)?;
    Ok(ResponseData::from_data(()))
}
