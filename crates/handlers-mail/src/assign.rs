use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::{MailAssignData, MailDetailData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error, log};
use super::detail::detail;

/// Ties a message to the transaction a person picked. The budget is not written: a rule's
/// category that differs is proposed for approval.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: MailAssignData,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let message = mail
        .assign(file_id, id, &data.transaction_id, Utc::now())
        .await;
    let message = message.map_err(intake_error)?;
    log(
        state,
        actor,
        file_id,
        (codes::MAIL_ASSIGNED, &data.transaction_id, Some(id)),
    )
    .await;
    tracing::info!(budget_id = %file_id, mail_id = %id, transaction_id = %data.transaction_id, "mail assigned");
    Ok(ResponseData::from_data(
        detail(state, scope, message).await?,
    ))
}
