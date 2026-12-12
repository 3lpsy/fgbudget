use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_wire::{MailDetailData, MailStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error};
use super::detail::detail;

/// A message a person pastes, read at once as mail that arrived is: it may be matched, or
/// make its transaction.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: MailStoreData,
) -> Result<ResponseData<MailDetailData>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let sender = data
        .sender
        .as_deref()
        .map(str::trim)
        .filter(|sender| !sender.is_empty());
    let pasted = (data.subject.as_str(), sender, data.text.as_str());
    let message = mail
        .paste(file_id, pasted, Utc::now())
        .await
        .map_err(intake_error)?;
    tracing::info!(budget_id = %file_id, mail_id = %message.id, state = message.state.as_str(), "mail pasted");
    Ok(ResponseData::from_data(
        detail(state, scope, message).await?,
    ))
}
