use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_mail::{count_messages, list_rules, mail_account};
use fgbudget_wire::{MailAnalysisData, MailSummaryData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{intake_error, mail_error, service};

/// The counts of a budget's mail and its settings; all zero while the feature is off.
pub async fn handle(
    state: &AppState,
    scope: &BudgetScope,
) -> Result<ResponseData<MailSummaryData>, ApiError> {
    let Some(mail) = service(state) else {
        return Ok(ResponseData::from_data(MailSummaryData::default()));
    };
    let file_id = &scope.file().id;
    let counts = count_messages(&state.db, file_id)
        .await
        .map_err(mail_error)?;
    let rules = list_rules(&state.db, file_id).await.map_err(mail_error)?;
    let (receives_forwarded_mail, address) =
        mail.forwarding_for(file_id).await.map_err(intake_error)?;
    let analysis = &mail.settings().analysis;
    Ok(ResponseData::from_data(MailSummaryData {
        enabled: true,
        address,
        receives_forwarded_mail,
        account_id: mail_account(&state.db, file_id).await.map_err(mail_error)?,
        is_model_on: mail.is_model_on(),
        analysis: MailAnalysisData {
            model: analysis.model.clone(),
            thinking: analysis.thinking,
            categorization_enabled: analysis.categorization_enabled,
            auto_apply: analysis.auto_apply,
            auto_confidence: analysis.auto_confidence,
            max_tokens: analysis.max_tokens,
            max_input_chars: analysis.max_input_chars,
            reply_retries: analysis.reply_retries,
            max_retries: analysis.max_retries,
        },
        pending: counts.pending,
        matched: counts.matched,
        created: counts.created,
        attention: counts.attention,
        ignored: counts.ignored,
        rules: u32::try_from(rules.len()).unwrap_or(u32::MAX),
    }))
}
