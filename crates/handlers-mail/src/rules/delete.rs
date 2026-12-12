use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::delete_rule;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::{data::ensure_enabled, data::ensure_person, data::log, data::mail_error};

/// Deletes a mail rule; the rules after it move up.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    if !delete_rule(&state.db, file_id, id, Utc::now())
        .await
        .map_err(mail_error)?
    {
        return Err(ApiError::not_found("Mail rule not found"));
    }
    log(state, actor, file_id, (codes::MAIL_RULE_DELETED, id, None)).await;
    Ok(ResponseData::from_data(()))
}
