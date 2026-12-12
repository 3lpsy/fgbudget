use std::path::PathBuf;

use serde::Deserialize;

use super::model::{ModelEndpoint, ensure_endpoint};
use super::paths::{path, word};
use crate::ConfigError;
use crate::env::Env;

/// The `[categorizer]` settings: the model that suggests categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorizerConfig {
    pub endpoint: ModelEndpoint,
    /// Room for the answer itself; `reasoning_tokens` is added while `thinking` is on.
    pub max_tokens: u32,
    /// Let a reasoning model think before it answers. Off, requests tell it not to.
    pub thinking: bool,
    pub reasoning_tokens: u32,
    /// How often a request that failed in transport is sent again.
    pub max_retries: u32,
    pub concurrency: usize,
    /// How often the model is asked again after a reply that is not the requested JSON,
    /// before the transaction gets no suggestion.
    pub reply_retries: u32,
    /// The wait before a failed request is sent again, times the attempt's number.
    pub retry_backoff_ms: u64,
    /// Transactions asked about in one request; 1 asks about each alone.
    pub batch_size: usize,
    /// The most characters of transaction data one request carries.
    pub batch_max_chars: usize,
    /// The most transactions one request for suggestions may name.
    pub suggest_max_items: u32,
    /// The most questions people's requests put to the model per budget and minute.
    pub suggest_per_minute: u32,
}

/// The `[categorizer]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct CategorizerFile {
    pub enabled: Option<bool>,
    pub reply_retries: Option<u32>,
    pub retry_backoff_ms: Option<u64>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key_file: Option<PathBuf>,
    pub request_timeout_secs: Option<u64>,
    pub connect_timeout_secs: Option<u64>,
    pub batch_size: Option<usize>,
    pub batch_max_chars: Option<usize>,
    pub max_tokens: Option<u32>,
    pub thinking: Option<bool>,
    pub reasoning_tokens: Option<u32>,
    pub max_retries: Option<u32>,
    pub concurrency: Option<usize>,
    pub ca_file: Option<PathBuf>,
    pub suggest_max_items: Option<u32>,
    pub suggest_per_minute: Option<u32>,
}

/// `None` unless `enabled`; then the URL and the model's name are both needed.
pub(crate) fn resolve(
    file: CategorizerFile,
    env: &Env,
) -> Result<Option<CategorizerConfig>, ConfigError> {
    if !env.setting("FGBUDGET_CATEGORIZER_ENABLED", file.enabled, false)? {
        return Ok(None);
    }
    let base_url = env.optional("FGBUDGET_CATEGORIZER_BASE_URL", file.base_url)?;
    let model = word(env, "FGBUDGET_CATEGORIZER_MODEL", file.model)?;
    let (Some(base_url), Some(model)) = (base_url, model) else {
        return Err(ConfigError::new(
            "categorizer.enabled needs base_url and model",
        ));
    };
    Ok(Some(CategorizerConfig {
        endpoint: ModelEndpoint {
            base_url: ensure_endpoint("FGBUDGET_CATEGORIZER_BASE_URL", &base_url)?,
            model,
            api_key_file: path(env, "FGBUDGET_CATEGORIZER_API_KEY_FILE", file.api_key_file)?,
            request_timeout_secs: env.number(
                "FGBUDGET_CATEGORIZER_REQUEST_TIMEOUT_SECS",
                file.request_timeout_secs,
                120,
                1..=600,
            )?,
            connect_timeout_secs: env.number(
                "FGBUDGET_CATEGORIZER_CONNECT_TIMEOUT_SECS",
                file.connect_timeout_secs,
                10,
                1..=120,
            )?,
            ca_file: path(env, "FGBUDGET_CATEGORIZER_CA_FILE", file.ca_file)?,
        },
        max_tokens: env.number(
            "FGBUDGET_CATEGORIZER_MAX_TOKENS",
            file.max_tokens,
            96,
            16..=1024,
        )?,
        thinking: env.setting("FGBUDGET_CATEGORIZER_THINKING", file.thinking, false)?,
        reasoning_tokens: env.number(
            "FGBUDGET_CATEGORIZER_REASONING_TOKENS",
            file.reasoning_tokens,
            1024,
            64..=8192,
        )?,
        reply_retries: env.number(
            "FGBUDGET_CATEGORIZER_REPLY_RETRIES",
            file.reply_retries,
            2,
            0..=5,
        )?,
        max_retries: env.number(
            "FGBUDGET_CATEGORIZER_MAX_RETRIES",
            file.max_retries,
            2,
            0..=5,
        )?,
        concurrency: env.number(
            "FGBUDGET_CATEGORIZER_CONCURRENCY",
            file.concurrency,
            2,
            1..=16,
        )?,
        retry_backoff_ms: env.number(
            "FGBUDGET_CATEGORIZER_RETRY_BACKOFF_MS",
            file.retry_backoff_ms,
            500,
            0..=60_000,
        )?,
        batch_size: env.number(
            "FGBUDGET_CATEGORIZER_BATCH_SIZE",
            file.batch_size,
            8,
            1..=50,
        )?,
        batch_max_chars: env.number(
            "FGBUDGET_CATEGORIZER_BATCH_MAX_CHARS",
            file.batch_max_chars,
            6000,
            500..=100_000,
        )?,
        suggest_max_items: env.number(
            "FGBUDGET_CATEGORIZER_SUGGEST_MAX_ITEMS",
            file.suggest_max_items,
            20,
            1..=100,
        )?,
        suggest_per_minute: env.number(
            "FGBUDGET_CATEGORIZER_SUGGEST_PER_MINUTE",
            file.suggest_per_minute,
            20,
            1..=600,
        )?,
    }))
}
