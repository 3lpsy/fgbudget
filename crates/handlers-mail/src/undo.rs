use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::MailDetailData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error, log};
use super::detail::{detail, message};

/// Deletes the transaction made from a message while the bank's row has not joined it; the
/// message waits again.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let made = message(state, scope, id)
        .await?
        .transaction_id
        .unwrap_or_default();
    let undone = mail
        .undo(file_id, id, Utc::now())
        .await
        .map_err(intake_error)?;
    log(state, actor, file_id, (codes::MAIL_UNDONE, &made, Some(id))).await;
    Ok(ResponseData::from_data(detail(state, scope, undone).await?))
}
