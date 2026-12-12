use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail_intake::BulkAction;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, ensure_person, intake_error};

/// Deletes one message with its text and files. A transaction made from it stays.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    let mail = ensure_enabled(state)?;
    ensure_person(actor)?;
    let ids = [id.to_owned()];
    let done = mail
        .bulk(&scope.file().id, &ids, BulkAction::Delete, Utc::now())
        .await;
    if done.map_err(intake_error)?.changed == 0 {
        return Err(ApiError::not_found("Message not found"));
    }
    Ok(ResponseData::from_data(()))
}
