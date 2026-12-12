use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::move_rule;
use fgbudget_wire::MailRuleMoveData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::{data::ensure_enabled, data::ensure_person, data::log, data::mail_error};

/// Puts a mail rule at a new place in the order rules are tried.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: MailRuleMoveData,
) -> Result<ResponseData<()>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let file_id = &scope.file().id;
    let moved = move_rule(&state.db, file_id, id, data.position, Utc::now()).await;
    if moved.map_err(mail_error)?.is_none() {
        return Err(ApiError::not_found("Mail rule not found"));
    }
    log(state, actor, file_id, (codes::MAIL_RULE_CHANGED, id, None)).await;
    Ok(ResponseData::from_data(()))
}
