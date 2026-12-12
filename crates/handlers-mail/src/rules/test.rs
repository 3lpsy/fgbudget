use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail_rules::{Facts, test};
use fgbudget_wire::{MailRuleTestData, MailRuleTestResultData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::conditions_of;
use crate::data::ensure_enabled;
use crate::detail::message;

/// Whether a drafted rule would take a stored message, condition by condition. Nothing is
/// written.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
    data: MailRuleTestData,
) -> Result<ResponseData<MailRuleTestResultData>, ApiError> {
    ensure_enabled(state)?;
    let found = message(state, scope, &data.message_id).await?;
    let recipients: Vec<String> = found.recipient.iter().cloned().collect();
    let facts = Facts::new(
        found.sender.as_deref(),
        found.forwarder.as_deref(),
        &recipients,
        &found.subject,
    );
    let held = test(&conditions_of(&data.conditions), &facts)
        .map_err(|error| ApiError::invalid(error.to_string()))?;
    Ok(ResponseData::from_data(MailRuleTestResultData {
        is_match: held.iter().all(|is_held| *is_held),
        conditions: held,
    }))
}
