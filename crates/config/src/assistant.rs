use std::path::PathBuf;

use serde::Deserialize;

use crate::bridge::{ModelEndpoint, ensure_endpoint, path, word};
use crate::env::Env;
use crate::{ConfigError, Http};

/// Days a conversation is kept after its last turn, unless `assistant.retention_days` says.
/// Also what the server keeps to while the assistant is off.
pub const DEFAULT_ASSISTANT_RETENTION_DAYS: u32 = 30;

/// The `[assistant]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AssistantFile {
    pub enabled: Option<bool>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_file: Option<PathBuf>,
    pub ca_file: Option<PathBuf>,
    pub request_timeout_secs: Option<u64>,
    pub connect_timeout_secs: Option<u64>,
    pub turn_timeout_secs: Option<u64>,
    pub max_tokens: Option<u32>,
    pub thinking: Option<bool>,
    pub reasoning_tokens: Option<u32>,
    pub max_retries: Option<u32>,
    pub max_tool_calls: Option<u32>,
    pub max_turns: Option<u32>,
    pub max_input_chars: Option<usize>,
    pub max_message_chars: Option<usize>,
    pub allow_proposals: Option<bool>,
    pub retention_days: Option<u32>,
    pub daily_turns: Option<u32>,
    pub concurrency: Option<usize>,
}

/// The `[assistant]` settings: the chat that reads a budget and may propose changes. Its own
/// model, apart from categorization's and mail's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantConfig {
    pub endpoint: ModelEndpoint,
    /// A whole turn, every model request and tool call in it.
    pub turn_timeout_secs: u64,
    /// Room for one reply; `reasoning_tokens` is added while `thinking` is on.
    pub max_tokens: u32,
    pub thinking: bool,
    pub reasoning_tokens: u32,
    /// How often a request that failed in transport is sent again.
    pub max_retries: u32,
    /// Tool calls one turn may make before the model must answer.
    pub max_tool_calls: u32,
    /// Turns one conversation may hold.
    pub max_turns: u32,
    /// Characters one request to the model carries in all.
    pub max_input_chars: usize,
    /// Characters of one message a person sends.
    pub max_message_chars: usize,
    /// Offer the propose tools. Proposals must be on too, and the caller able to write.
    pub allow_proposals: bool,
    /// A conversation untouched this long is deleted.
    pub retention_days: u32,
    /// Turns one user may take in 24 hours.
    pub daily_turns: u32,
    /// Turns in flight across the server.
    pub concurrency: usize,
}

/// `None` unless `enabled`; then the URL and the model's name are both needed.
pub(crate) fn resolve(
    file: AssistantFile,
    env: &Env,
) -> Result<Option<AssistantConfig>, ConfigError> {
    if !env.setting("FGBUDGET_ASSISTANT_ENABLED", file.enabled, false)? {
        return Ok(None);
    }
    let base_url = env.optional("FGBUDGET_ASSISTANT_BASE_URL", file.base_url)?;
    let model = word(env, "FGBUDGET_ASSISTANT_MODEL", file.model)?;
    let (Some(base_url), Some(model)) = (base_url, model) else {
        return Err(ConfigError::new(
            "assistant.enabled needs base_url and model",
        ));
    };
    let endpoint = ModelEndpoint {
        base_url: ensure_endpoint("FGBUDGET_ASSISTANT_BASE_URL", &base_url)?,
        model,
        api_key_file: path(env, "FGBUDGET_ASSISTANT_API_KEY_FILE", file.api_key_file)?,
        request_timeout_secs: env.number(
            "FGBUDGET_ASSISTANT_REQUEST_TIMEOUT_SECS",
            file.request_timeout_secs,
            120,
            1..=600,
        )?,
        connect_timeout_secs: env.number(
            "FGBUDGET_ASSISTANT_CONNECT_TIMEOUT_SECS",
            file.connect_timeout_secs,
            10,
            1..=120,
        )?,
        ca_file: path(env, "FGBUDGET_ASSISTANT_CA_FILE", file.ca_file)?,
    };
    let config = AssistantConfig {
        endpoint,
        turn_timeout_secs: env.number(
            "FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS",
            file.turn_timeout_secs,
            240,
            1..=3600,
        )?,
        max_tokens: env.number(
            "FGBUDGET_ASSISTANT_MAX_TOKENS",
            file.max_tokens,
            1024,
            256..=8192,
        )?,
        thinking: env.setting("FGBUDGET_ASSISTANT_THINKING", file.thinking, false)?,
        reasoning_tokens: env.number(
            "FGBUDGET_ASSISTANT_REASONING_TOKENS",
            file.reasoning_tokens,
            1024,
            64..=8192,
        )?,
        max_retries: env.number("FGBUDGET_ASSISTANT_MAX_RETRIES", file.max_retries, 1, 0..=5)?,
        max_tool_calls: env.number(
            "FGBUDGET_ASSISTANT_MAX_TOOL_CALLS",
            file.max_tool_calls,
            8,
            1..=32,
        )?,
        max_turns: env.number("FGBUDGET_ASSISTANT_MAX_TURNS", file.max_turns, 40, 1..=200)?,
        max_input_chars: env.number(
            "FGBUDGET_ASSISTANT_MAX_INPUT_CHARS",
            file.max_input_chars,
            48_000,
            4_000..=400_000,
        )?,
        max_message_chars: env.number(
            "FGBUDGET_ASSISTANT_MAX_MESSAGE_CHARS",
            file.max_message_chars,
            2_000,
            100..=20_000,
        )?,
        allow_proposals: env.setting(
            "FGBUDGET_ASSISTANT_ALLOW_PROPOSALS",
            file.allow_proposals,
            false,
        )?,
        retention_days: env.number(
            "FGBUDGET_ASSISTANT_RETENTION_DAYS",
            file.retention_days,
            DEFAULT_ASSISTANT_RETENTION_DAYS,
            1..=3650,
        )?,
        daily_turns: env.number(
            "FGBUDGET_ASSISTANT_DAILY_TURNS",
            file.daily_turns,
            200,
            1..=10_000,
        )?,
        concurrency: env.number(
            "FGBUDGET_ASSISTANT_CONCURRENCY",
            file.concurrency,
            2,
            1..=16,
        )?,
    };
    ensure_room(&config)?;
    Ok(Some(config))
}

// A message the person may send must leave the instructions and tool answers room.
fn ensure_room(config: &AssistantConfig) -> Result<(), ConfigError> {
    let (message, input) = (config.max_message_chars, config.max_input_chars);
    if message.saturating_mul(2) > input {
        return Err(ConfigError::new(format!(
            "FGBUDGET_ASSISTANT_MAX_MESSAGE_CHARS ({message}) is above half of \
             FGBUDGET_ASSISTANT_MAX_INPUT_CHARS ({input})"
        )));
    }
    Ok(())
}

/// A turn waits on the model under the long route deadline: a turn allowed longer would be
/// cut off by the router, and a single request allowed longer than the turn never finishes.
pub(crate) fn ensure_fits_route(
    assistant: Option<&AssistantConfig>,
    http: &Http,
) -> Result<(), ConfigError> {
    let Some(assistant) = assistant else {
        return Ok(());
    };
    let (turn, route) = (assistant.turn_timeout_secs, http.long_request_timeout_secs);
    if turn > route {
        return Err(ConfigError::new(format!(
            "FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS (assistant.turn_timeout_secs, {turn}) is above \
             FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS (http.long_request_timeout_secs, {route}): \
             lower the first or raise the second"
        )));
    }
    let request = assistant.endpoint.request_timeout_secs;
    if request > turn {
        return Err(ConfigError::new(format!(
            "FGBUDGET_ASSISTANT_REQUEST_TIMEOUT_SECS (assistant.request_timeout_secs, {request}) \
             is above FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS (assistant.turn_timeout_secs, {turn})"
        )));
    }
    Ok(())
}
