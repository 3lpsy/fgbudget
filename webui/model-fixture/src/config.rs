//! The pretend server's settings: a few of each kind, one the environment decides and one
//! only the start of the server can choose.
use fgbudget_webui_model::{
    BackendError, ServerConfigData, ServerConfigInput, ServerSettingData, SettingKind,
    SettingSource, SettingUnit,
};

fn entry(key: &str, kind: SettingKind, value: &str) -> ServerSettingData {
    ServerSettingData {
        key: format!("FGBUDGET_{key}"),
        kind,
        editable: true,
        active: Some(value.into()),
        next: Some(value.into()),
        ..Default::default()
    }
}

fn switch(key: &str, is_on: bool) -> ServerSettingData {
    entry(
        key,
        SettingKind::Switch,
        if is_on { "true" } else { "false" },
    )
}

fn text(key: &str, value: &str) -> ServerSettingData {
    entry(key, SettingKind::Text, value)
}

fn number(
    key: &str,
    value: u32,
    low: u32,
    high: u32,
    unit: Option<SettingUnit>,
) -> ServerSettingData {
    ServerSettingData {
        min: Some(low.to_string()),
        max: Some(high.to_string()),
        unit,
        ..entry(key, SettingKind::Integer, &value.to_string())
    }
}

fn secret(key: &str) -> ServerSettingData {
    ServerSettingData {
        active: None,
        next: None,
        active_set: Some(true),
        next_set: Some(true),
        saved_set: Some(false),
        secret: true,
        ..text(key, "")
    }
}

pub(super) fn seed() -> ServerConfigData {
    let (days, percent, seconds) = (
        Some(SettingUnit::Days),
        Some(SettingUnit::Percent),
        Some(SettingUnit::Seconds),
    );
    ServerConfigData {
        revision: 0,
        entries: vec![
            switch("BANK_SYNC_ENABLED", true),
            switch("BANK_SYNC_INCLUDE_PENDING", false),
            number("BANK_SYNC_INTERVAL_SECS", 3600, 900, 86_400, seconds),
            ServerSettingData {
                source: SettingSource::Env,
                ..text("CATEGORIZER_BASE_URL", "http://models.example:4000/v1")
            },
            switch("CATEGORIZER_ENABLED", true),
            secret("CATEGORIZER_API_KEY_FILE"),
            text("CATEGORIZER_MODEL", "local-small"),
            number("CATEGORIZER_MAX_RETRIES", 2, 0, 5, None),
            ServerSettingData {
                editable: false,
                ..text("CONFIG", "(unset)")
            },
            number("HTTP_REQUEST_TIMEOUT_SECS", 30, 1, 600, seconds),
            switch("INBOX_AUTO_APPLY", false),
            number("INBOX_AUTO_CONFIDENCE", 90, 0, 100, percent),
            number("INBOX_SURE_CONFIDENCE", 80, 0, 100, percent),
            ServerSettingData {
                source: SettingSource::Flag,
                ..text("LISTEN", "127.0.0.1:5006")
            },
            text("LOG_LEVEL", "info"),
            switch("MAIL_AI_AUTO_APPLY", false),
            secret("MAIL_AI_API_KEY_FILE"),
            switch("MAIL_AI_CATEGORIZATION_ENABLED", true),
            switch("MAIL_AI_ENABLED", true),
            text("MAIL_AI_MODEL", "local-small"),
            switch("PROPOSALS_ENABLED", true),
            number("PROPOSALS_EXPIRE_DAYS", 14, 1, 365, days),
            number("RECURRING_AMOUNT_TOLERANCE_PERCENT", 15, 0, 100, percent),
            number("RECURRING_DATE_DRIFT_DAYS", 4, 0, 10, days),
            switch("RECURRING_ENABLED", true),
            number("RECURRING_HISTORY_DAYS", 800, 90, 3650, days),
            number("RECURRING_MAX_SUGGESTIONS", 100, 1, 1000, None),
            number("RECURRING_MIN_OCCURRENCES", 3, 2, 12, None),
            number("RECURRING_MISSED_GRACE_DAYS", 5, 0, 60, days),
            number("STORAGE_OPEN_BUDGETS", 8, 1, 64, None),
            switch("WORKER_ENABLED", true),
            number("WORKER_POLL_INTERVAL_SECS", 60, 5, 3600, seconds),
        ],
    }
}

/// Why the pretend server refuses a value for a setting, as the real one would.
fn refusal(entry: &ServerSettingData, value: &str) -> Option<String> {
    let key = &entry.key;
    match entry.kind {
        SettingKind::Switch if !matches!(value, "true" | "false") => Some(format!("invalid {key}")),
        SettingKind::Integer => {
            let (low, high) = (entry.min.as_deref()?, entry.max.as_deref()?);
            let range = low.parse::<i64>().ok()?..=high.parse::<i64>().ok()?;
            match value.parse::<i64>() {
                Ok(number) if range.contains(&number) => None,
                Ok(_) => Some(format!("{key} must be {low} to {high}")),
                Err(_) => Some(format!("invalid {key}")),
            }
        }
        _ => None,
    }
}

/// Saves the changes for the next start, or refuses all of them naming the setting at fault.
pub(super) fn apply(
    config: &mut ServerConfigData,
    input: &ServerConfigInput,
) -> Result<(), BackendError> {
    if input.revision != config.revision {
        return Err(BackendError::invalid(
            "settings changed; refresh before saving",
        ));
    }
    for (key, value) in &input.changes {
        let entry = config.entries.iter().find(|entry| entry.key == *key);
        let entry = entry.filter(|entry| entry.editable);
        let entry =
            entry.ok_or_else(|| BackendError::invalid("unknown or bootstrap-only setting"))?;
        if let Some(message) = value.as_deref().and_then(|value| refusal(entry, value)) {
            return Err(BackendError::InvalidField {
                field: key.clone(),
                message,
            });
        }
    }
    for entry in &mut config.entries {
        let Some(value) = input.changes.get(&entry.key) else {
            continue;
        };
        if entry.secret {
            entry.saved_set = Some(value.is_some());
        } else {
            entry.saved.clone_from(value);
            // The environment and flags still decide; a removed override returns to what runs.
            if !entry.is_locked() {
                entry.next = value.clone().or_else(|| entry.active.clone());
                entry.source = if value.is_some() {
                    SettingSource::Saved
                } else {
                    SettingSource::Default
                };
            }
        }
        entry.pending = entry.secret || entry.next != entry.active;
    }
    config.revision += 1;
    Ok(())
}
