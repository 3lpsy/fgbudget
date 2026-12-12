use chrono::Utc;
use fgbudget_activity_log::codes;
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::{NewRule, create_rule};
use fgbudget_wire::{MailRuleData, MailRuleStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{actions_of, conditions_of, ensure_targets, rule_data};
use crate::{data::ensure_enabled, data::ensure_person, data::log, data::mail_error};

/// A new mail rule, last unless a position is given.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: MailRuleStoreData,
) -> Result<ResponseData<MailRuleData>, ApiError> {
    ensure_enabled(state)?;
    ensure_person(actor)?;
    let actions = actions_of(data.actions);
    ensure_targets(scope, &actions).await?;
    let new = NewRule {
        name: data.name.trim().to_owned(),
        conditions: conditions_of(&data.conditions),
        actions,
        position: data.position,
    };
    let file_id = &scope.file().id;
    let rule = create_rule(&state.db, file_id, new, Utc::now())
        .await
        .map_err(mail_error)?;
    log(
        state,
        actor,
        file_id,
        (codes::MAIL_RULE_ADDED, &rule.id, None),
    )
    .await;
    tracing::info!(budget_id = %file_id, mail_rule_id = %rule.id, "mail rule added");
    Ok(ResponseData::from_data(rule_data(rule)))
}
