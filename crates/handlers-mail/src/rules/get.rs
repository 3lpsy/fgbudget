use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::find_rule;
use fgbudget_wire::MailRuleData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::rule_data;
use crate::{data::ensure_enabled, data::mail_error};

/// One mail rule.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    id: &str,
) -> Result<ResponseData<MailRuleData>, ApiError> {
    ensure_enabled(state)?;
    let rule = find_rule(&state.db, &scope.file().id, id)
        .await
        .map_err(mail_error)?;
    let rule = rule.ok_or_else(|| ApiError::not_found("Mail rule not found"))?;
    Ok(ResponseData::from_data(rule_data(rule)))
}
