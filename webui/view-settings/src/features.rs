use dioxus::prelude::*;
use fgbudget_webui_hook_resource::{use_account_directory, use_backend_resource};
use fgbudget_webui_model::size_words;

use crate::config::{ConfigSection, Group, Row};
use crate::setting::{loaded, on_off};

#[component]
pub(crate) fn Assistant() -> Element {
    let found = use_backend_resource(|backend| async move { backend.assistant().await });
    let assistant = match loaded(found, "Assistant") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let access = if assistant.can_propose {
        "Read and propose changes"
    } else {
        "Read only"
    };
    let rows = [
        assistant
            .model
            .map(|model| Row::setting("FGBUDGET_ASSISTANT_MODEL", "Model", model)),
        Some(Row::fact("Your access", access)),
    ];
    rsx! {
        ConfigSection { title: "Assistant", total: on_off(assistant.enabled), group: Group::Assistant,
            rows: if assistant.enabled { rows.into_iter().flatten().collect() } else { Vec::new() },
        }
    }
}

#[component]
pub(crate) fn Reference() -> Element {
    let found = use_backend_resource(|backend| async move { backend.reference_summary().await });
    let reference = match loaded(found, "Reference Data") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let pdf = match reference.max_pdf_bytes {
        0 => "Off".to_owned(),
        bytes => format!("Up to {}", size_words(u64::from(bytes))),
    };
    let rows = vec![
        Row::fact("PDF import", pdf),
        Row::fact("Model analysis", on_off(reference.is_model_on)),
        Row::fact("Proposals", on_off(reference.is_proposals_on)),
    ];
    rsx! {
        ConfigSection { title: "Reference Data", total: on_off(reference.enabled), group: Group::Reference,
            rows: if reference.enabled { rows } else { Vec::new() },
        }
    }
}

#[component]
pub(crate) fn Mail() -> Element {
    let found = use_backend_resource(|backend| async move { backend.mail_summary().await });
    let accounts = use_account_directory().loaded();
    let mail = match loaded(found, "Received Mail") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let account = mail.account_id.as_ref().and_then(|id| {
        accounts
            .iter()
            .find(|account| account.id == *id && !account.closed)
    });
    let intake = if mail.receives_forwarded_mail {
        "Paste or forward"
    } else {
        "Paste"
    };
    let forward = mail.address.filter(|_| mail.receives_forwarded_mail);
    let rows = [
        Some(Row::fact("Intake", intake)),
        forward.map(|address| Row::setting("FGBUDGET_MAIL_ADDRESS", "Forward to", address)),
        Some(Row::fact(
            "Default account",
            account.map_or("None", |account| account.name.as_str()),
        )),
    ];
    rsx! {
        ConfigSection { title: "Received Mail", total: on_off(mail.enabled), group: Group::Mail,
            rows: if mail.enabled { rows.into_iter().flatten().collect() } else { Vec::new() },
        }
    }
}

#[component]
pub(crate) fn MailAnalysis() -> Element {
    let found = use_backend_resource(|backend| async move { backend.mail_summary().await });
    let mail = match loaded(found, "AI Mail Analysis") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let analysis = mail.analysis;
    let rows = vec![
        Row::setting(
            "FGBUDGET_MAIL_AI_MODEL",
            "Parsing model",
            analysis.model.unwrap_or_else(|| "None".to_owned()),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_THINKING",
            "Thinking",
            on_off(analysis.thinking),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_CATEGORIZATION_ENABLED",
            "AI categorization",
            on_off(analysis.categorization_enabled),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_AUTO_APPLY",
            "Auto-apply",
            on_off(analysis.auto_apply),
        ),
        Row::fact(
            "Auto-apply threshold",
            format!("{}%", analysis.auto_confidence),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_MAX_TOKENS",
            "Reply tokens",
            analysis.max_tokens.to_string(),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_MAX_INPUT_CHARS",
            "Input characters",
            analysis.max_input_chars.to_string(),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_REPLY_RETRIES",
            "Reply retries",
            analysis.reply_retries.to_string(),
        ),
        Row::setting(
            "FGBUDGET_MAIL_AI_MAX_RETRIES",
            "Transport retries",
            analysis.max_retries.to_string(),
        ),
    ];
    rsx! {
        ConfigSection { title: "AI Mail Analysis", total: on_off(mail.is_model_on), group: Group::MailAnalysis,
            rows: if mail.is_model_on { rows } else { Vec::new() },
        }
    }
}

#[component]
pub(crate) fn Proposals() -> Element {
    let found = use_backend_resource(|backend| async move { backend.proposal_settings().await });
    let settings = match loaded(found, "Proposals") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let rows = vec![
        Row::setting(
            "FGBUDGET_PROPOSALS_EXPIRE_DAYS",
            "Pending expiry",
            format!("{} days", settings.expire_days),
        ),
        Row::setting(
            "FGBUDGET_PROPOSALS_RETENTION_DAYS",
            "Retention",
            format!("{} days", settings.retention_days),
        ),
        Row::setting(
            "FGBUDGET_PROPOSALS_MAX_PENDING",
            "Maximum pending per budget",
            settings.max_pending.to_string(),
        ),
        Row::setting(
            "FGBUDGET_PROPOSALS_API_KEYS_MAY_APPROVE",
            "API keys may approve or reject",
            on_off(settings.api_keys_may_approve),
        ),
    ];
    rsx! {
        ConfigSection { title: "Proposals", total: on_off(settings.enabled), group: Group::Proposals, rows }
    }
}

#[component]
pub(crate) fn Recurring() -> Element {
    let found = use_backend_resource(|backend| async move { backend.recurring_settings().await });
    let settings = match loaded(found, "Recurring") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let rows = vec![
        Row::setting(
            "FGBUDGET_RECURRING_HISTORY_DAYS",
            "History window",
            format!("{} days", settings.history_days),
        ),
        Row::setting(
            "FGBUDGET_RECURRING_MIN_OCCURRENCES",
            "Minimum occurrences",
            settings.min_occurrences.to_string(),
        ),
        Row::setting(
            "FGBUDGET_RECURRING_DATE_DRIFT_DAYS",
            "Date drift",
            format!("{} days", settings.date_drift_days),
        ),
        Row::setting(
            "FGBUDGET_RECURRING_AMOUNT_TOLERANCE_PERCENT",
            "Amount tolerance",
            format!("{}%", settings.amount_tolerance_percent),
        ),
        Row::setting(
            "FGBUDGET_RECURRING_MISSED_GRACE_DAYS",
            "Missed grace period",
            format!("{} days", settings.missed_grace_days),
        ),
        Row::setting(
            "FGBUDGET_RECURRING_MAX_SUGGESTIONS",
            "Maximum suggestions",
            settings.max_suggestions.to_string(),
        ),
    ];
    rsx! {
        ConfigSection { title: "Recurring", total: on_off(settings.enabled), group: Group::Recurring, rows }
    }
}
