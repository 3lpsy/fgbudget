use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use fgbudget_assistant::{Assistant, AssistantSettings, ChatModel, Limits, ModelSettings};
use fgbudget_config::{AssistantConfig, Config, DEFAULT_ASSISTANT_RETENTION_DAYS};
use fgbudget_conversations::Conversations;
use fgbudget_handlers::AppState;
use fgbudget_orm::DbConnection;

/// How often conversations past their retention are deleted.
const EVERY: Duration = Duration::from_secs(3600);

/// The assistant's model and limits, its key and CA file read now so a bad one stops the
/// start. `None` while `assistant.enabled` is off.
pub(crate) fn build(config: &Config) -> anyhow::Result<Option<Arc<Assistant>>> {
    let Some(assistant) = &config.assistant else {
        return Ok(None);
    };
    let (mut endpoint, http) = fgbudget_worker::model_endpoint(
        &assistant.endpoint,
        "assistant.api_key_file",
        "assistant.ca_file",
    )
    .context("could not set up the assistant's model")?;
    endpoint.max_retries = assistant.max_retries;
    let model = ChatModel::new(
        http,
        endpoint,
        ModelSettings {
            max_tokens: assistant.max_tokens,
            thinking: assistant.thinking,
            reasoning_tokens: assistant.reasoning_tokens,
        },
    );
    Ok(Some(Arc::new(Assistant::new(
        Arc::new(model),
        settings(assistant),
    ))))
}

fn settings(config: &AssistantConfig) -> AssistantSettings {
    AssistantSettings {
        model_name: config.endpoint.model.clone(),
        limits: Limits {
            max_tool_calls: config.max_tool_calls,
            max_input_chars: config.max_input_chars,
            turn_timeout: Duration::from_secs(config.turn_timeout_secs),
        },
        allow_proposals: config.allow_proposals,
        max_turns: config.max_turns,
        max_message_chars: config.max_message_chars,
        daily_turns: config.daily_turns,
        retention_days: config.retention_days,
        concurrency: config.concurrency,
    }
}

async fn prune(db: &DbConnection, days: u32) {
    let older_than = Utc::now() - chrono::Duration::days(i64::from(days));
    match Conversations::new(db.clone()).prune(older_than).await {
        Ok(0) => {}
        Ok(removed) => tracing::info!(removed, "old assistant conversations deleted"),
        Err(error) => tracing::error!(%error, "old assistant conversations could not be deleted"),
    }
}

/// Deletes conversations past `assistant.retention_days`, now and every hour. While the
/// assistant is off its stored conversations still expire, after the default days.
pub(crate) fn keep(state: &AppState) {
    let days = state
        .assistant
        .as_ref()
        .map_or(DEFAULT_ASSISTANT_RETENTION_DAYS, |it| {
            it.settings().retention_days
        });
    let db = state.db.clone();
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(EVERY);
        loop {
            ticks.tick().await;
            prune(&db, days).await;
        }
    });
}
