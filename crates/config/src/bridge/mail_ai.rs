use std::path::PathBuf;

use serde::Deserialize;

use super::model::{ModelEndpoint, ensure_endpoint};
use super::paths::{path, word};
use crate::ConfigError;
use crate::env::Env;

/// The `[mail_ai]` settings: the model that reads what mail rules and patterns missed. Its
/// own endpoint, apart from categorization's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailAiConfig {
    pub endpoint: ModelEndpoint,
    pub categorization_enabled: bool,
    pub auto_apply: bool,
    /// Room for the whole reply; `reasoning_tokens` is added while `thinking` is on.
    pub max_tokens: u32,
    /// Let a reasoning model think first. Off, requests tell it not to.
    pub thinking: bool,
    pub reasoning_tokens: u32,
    /// Characters of a message's cleaned text one request carries.
    pub max_input_chars: usize,
    /// How often the model is asked again after a reply that fails validation.
    pub reply_retries: u32,
    /// How often a request that failed in transport is sent again.
    pub max_retries: u32,
}

/// The `[mail_ai]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MailAiFile {
    pub enabled: Option<bool>,
    pub categorization_enabled: Option<bool>,
    pub auto_apply: Option<bool>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_file: Option<PathBuf>,
    pub ca_file: Option<PathBuf>,
    pub request_timeout_secs: Option<u64>,
    pub connect_timeout_secs: Option<u64>,
    pub max_tokens: Option<u32>,
    pub thinking: Option<bool>,
    pub reasoning_tokens: Option<u32>,
    pub max_input_chars: Option<usize>,
    pub reply_retries: Option<u32>,
    pub max_retries: Option<u32>,
}

/// `None` unless `enabled`; then the URL and the model's name are both needed.
pub(crate) fn resolve(file: MailAiFile, env: &Env) -> Result<Option<MailAiConfig>, ConfigError> {
    if !env.setting("FGBUDGET_MAIL_AI_ENABLED", file.enabled, false)? {
        return Ok(None);
    }
    let base_url = env.optional("FGBUDGET_MAIL_AI_BASE_URL", file.base_url)?;
    let model = word(env, "FGBUDGET_MAIL_AI_MODEL", file.model)?;
    let (Some(base_url), Some(model)) = (base_url, model) else {
        return Err(ConfigError::new("mail_ai.enabled needs base_url and model"));
    };
    Ok(Some(MailAiConfig {
        categorization_enabled: env.setting(
            "FGBUDGET_MAIL_AI_CATEGORIZATION_ENABLED",
            file.categorization_enabled,
            false,
        )?,
        auto_apply: env.setting("FGBUDGET_MAIL_AI_AUTO_APPLY", file.auto_apply, false)?,
        endpoint: ModelEndpoint {
            base_url: ensure_endpoint("FGBUDGET_MAIL_AI_BASE_URL", &base_url)?,
            model,
            api_key_file: path(env, "FGBUDGET_MAIL_AI_API_KEY_FILE", file.api_key_file)?,
            request_timeout_secs: env.number(
                "FGBUDGET_MAIL_AI_REQUEST_TIMEOUT_SECS",
                file.request_timeout_secs,
                60,
                1..=600,
            )?,
            connect_timeout_secs: env.number(
                "FGBUDGET_MAIL_AI_CONNECT_TIMEOUT_SECS",
                file.connect_timeout_secs,
                10,
                1..=120,
            )?,
            ca_file: path(env, "FGBUDGET_MAIL_AI_CA_FILE", file.ca_file)?,
        },
        max_tokens: env.number(
            "FGBUDGET_MAIL_AI_MAX_TOKENS",
            file.max_tokens,
            1024,
            256..=4096,
        )?,
        thinking: env.setting("FGBUDGET_MAIL_AI_THINKING", file.thinking, false)?,
        reasoning_tokens: env.number(
            "FGBUDGET_MAIL_AI_REASONING_TOKENS",
            file.reasoning_tokens,
            1024,
            64..=8192,
        )?,
        max_input_chars: env.number(
            "FGBUDGET_MAIL_AI_MAX_INPUT_CHARS",
            file.max_input_chars,
            8000,
            200..=100_000,
        )?,
        reply_retries: env.number(
            "FGBUDGET_MAIL_AI_REPLY_RETRIES",
            file.reply_retries,
            2,
            0..=5,
        )?,
        max_retries: env.number("FGBUDGET_MAIL_AI_MAX_RETRIES", file.max_retries, 1, 0..=5)?,
    }))
}
