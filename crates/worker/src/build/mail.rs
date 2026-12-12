use std::sync::Arc;

use fgbudget_config::{Bridge, Tz};
use fgbudget_mail_intake::{AnalysisSettings, Inbound as MailInbound, Mail, MailSettings, Wish};
use fgbudget_mail_read::{ModelReader, ModelSettings};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use tokio::sync::mpsc::Receiver;

use super::inbound::{policy, store};
use super::models::endpoint;
use crate::WorkerError;

/// The mail service and the end its wishes arrive at.
type MailParts = (Arc<Mail>, Receiver<Wish>);

/// The model `[mail_ai]` names, with its own reasoning rule.
fn reader(config: &Bridge) -> Result<Option<ModelReader>, WorkerError> {
    let Some(ai) = &config.mail_ai else {
        return Ok(None);
    };
    let (mut model, http) = endpoint(&ai.endpoint, "mail_ai.api_key_file", "mail_ai.ca_file")?;
    model.thinking = ai.thinking;
    model.reasoning_tokens = ai.reasoning_tokens;
    model.max_retries = ai.max_retries;
    let mut settings = ModelSettings::new(model);
    settings.max_tokens = ai.max_tokens;
    settings.max_input_chars = ai.max_input_chars;
    settings.reply_retries = ai.reply_retries;
    let reader =
        ModelReader::new(http, settings).map_err(|error| WorkerError::setup("mail_ai", error))?;
    Ok(Some(reader))
}

/// Received mail, when `[mail] enabled`, and the end its wishes arrive at.
pub(crate) fn mail(
    config: &Bridge,
    db: &DbConnection,
    budgets: &Arc<Registry>,
    timezone: Tz,
    reference: Option<fgbudget_reference::ContextSource>,
    inbox: &Arc<fgbudget_inbox::Inbox>,
) -> Result<Option<MailParts>, WorkerError> {
    let from = &config.mail;
    if !from.enabled {
        return Ok(None);
    }
    let mut settings = MailSettings::new(from.match_window_days, from.match_tolerance_percent)
        .map_err(|error| WorkerError::setup("mail", error))?;
    settings.retention_days = from.retention_days;
    settings.max_attempts = from.max_attempts;
    settings.max_per_run = from.max_per_run;
    settings.timezone = timezone;
    if let Some(ai) = &config.mail_ai {
        settings.analysis = AnalysisSettings {
            model: Some(ai.endpoint.model.clone()),
            thinking: ai.thinking,
            categorization_enabled: ai.categorization_enabled,
            auto_apply: ai.auto_apply,
            auto_confidence: config.inbox.auto_confidence,
            max_tokens: ai.max_tokens,
            max_input_chars: ai.max_input_chars,
            reply_retries: ai.reply_retries,
            max_retries: ai.max_retries,
        };
    }
    let inbound = match &from.inbound {
        Some(bucket) => {
            settings.limits.max_bytes = bucket.max_message_bytes;
            Some(MailInbound {
                store: store(bucket)?,
                policy: policy(bucket)?,
            })
        }
        None => None,
    };
    let (mail, wishes) = Mail::new(
        db.clone(),
        Arc::clone(budgets),
        settings,
        inbound,
        reader(config)?,
    );
    let mail = mail
        .with_categorization(Arc::clone(inbox))
        .with_reference(reference)
        .with_target(from.budget_file.clone(), from.address.clone());
    Ok(Some((Arc::new(mail), wishes)))
}
