use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers_mail::data::{ensure_enabled, log, mail_error, rfc3339, service};
use fgbudget_mail::{find_details, mail_by_transaction, put_details};
use fgbudget_wire::{TransactionDetailsData, TransactionDetailsStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::whole;

async fn details(
    state: &AppState,
    file_id: &str,
    transaction_id: &str,
) -> Result<TransactionDetailsData, ApiError> {
    let found = find_details(&state.db, file_id, transaction_id)
        .await
        .map_err(mail_error)?;
    let ids = [transaction_id.to_owned()];
    let tied = mail_by_transaction(&state.db, file_id, &ids)
        .await
        .map_err(mail_error)?;
    Ok(TransactionDetailsData {
        transaction_id: transaction_id.to_owned(),
        text: found
            .as_ref()
            .map(|found| found.text.clone())
            .unwrap_or_default(),
        updated_at: found.map(|found| rfc3339(found.updated_at)),
        mail_id: tied.get(transaction_id).cloned(),
    })
}

/// `GET /transactions/{id}/details`: the long text kept beside a transaction on the server,
/// never synced to Actual clients. Empty while received mail is off.
pub async fn get(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<TransactionDetailsData>, ApiError> {
    let file_id = scope.file().id.clone();
    {
        let mut budget = scope.read().await?;
        whole(budget.db().await?, id).await?;
    }
    if service(state).is_none() {
        let empty = TransactionDetailsData {
            transaction_id: id.to_owned(),
            ..Default::default()
        };
        return Ok(ResponseData::from_data(empty));
    }
    Ok(ResponseData::from_data(details(state, &file_id, id).await?))
}

/// `PUT /transactions/{id}/details`: the whole text; empty removes it.
pub async fn put(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: TransactionDetailsStoreData,
) -> Result<ResponseData<TransactionDetailsData>, ApiError> {
    ensure_enabled(state)?;
    let file_id = scope.file().id.clone();
    {
        let mut budget = scope.open().await?;
        whole(budget.db().await?, id).await?;
    }
    put_details(&state.db, &file_id, id, &data.text, Utc::now())
        .await
        .map_err(mail_error)?;
    log(state, actor, &file_id, (codes::DETAILS_CHANGED, id, None)).await;
    tracing::info!(budget_id = %file_id, transaction_id = %id, chars = data.text.chars().count(), "transaction details written");
    Ok(ResponseData::from_data(details(state, &file_id, id).await?))
}
