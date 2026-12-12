use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::MailDetailData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error, log};
use super::detail::detail;

/// Makes the transaction a waiting message is about, in its chosen account or the mail
/// account, uncleared so the bank's row joins it.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let message = mail
        .create_for(file_id, id, Utc::now())
        .await
        .map_err(intake_error)?;
    let made = message.transaction_id.clone().unwrap_or_default();
    log(
        state,
        actor,
        file_id,
        (codes::MAIL_CREATED, &made, Some(id)),
    )
    .await;
    tracing::info!(budget_id = %file_id, mail_id = %id, transaction_id = %made, "transaction made from mail");
    Ok(ResponseData::from_data(
        detail(state, scope, message).await?,
    ))
}
