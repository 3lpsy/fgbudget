use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::{RuleEdit, update_rule};
use fgbudget_wire::{MailRuleData, MailRuleUpdateData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{actions_of, conditions_of, ensure_targets, rule_data};
use crate::{data::ensure_enabled, data::ensure_person, data::log, data::mail_error};

/// Changes a mail rule: what is given replaces what it had.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    data: MailRuleUpdateData,
) -> Result<ResponseData<MailRuleData>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let actions = data.actions.map(actions_of);
    if let Some(actions) = &actions {
        ensure_targets(scope, actions).await?;
    }
    let edit = RuleEdit {
        name: data.name.map(|name| name.trim().to_owned()),
        conditions: data.conditions.as_deref().map(conditions_of),
        actions,
    };
    let file_id = &scope.file().id;
    let rule = update_rule(&state.db, file_id, id, edit, Utc::now())
        .await
        .map_err(mail_error)?;
    let rule = rule.ok_or_else(|| ApiError::not_found("Mail rule not found"))?;
    log(state, actor, file_id, (codes::MAIL_RULE_CHANGED, id, None)).await;
    Ok(ResponseData::from_data(rule_data(rule)))
}
