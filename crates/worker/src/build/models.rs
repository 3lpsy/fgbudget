use std::time::Duration;

use fgbudget_categorizer::{ApiKey, Categorizer, Endpoint, Settings};
use fgbudget_config::{CategorizerConfig, ModelEndpoint, read_secret_file};

use super::http::{Timeouts, client, is_https};
use crate::WorkerError;

/// A model endpoint's settings and the HTTP client that reaches it, its key read from its file.
/// The server's assistant reaches its model with the same.
pub fn endpoint(
    config: &ModelEndpoint,
    key_setting: &'static str,
    ca_setting: &'static str,
) -> Result<(Settings, reqwest::Client), WorkerError> {
    let parsed = Endpoint::parse(&config.base_url)
        .map_err(|error| WorkerError::setup("model base_url", error))?;
    let mut settings = Settings::new(parsed, &config.model);
    settings.request_timeout = Duration::from_secs(config.request_timeout_secs);
    if let Some(path) = &config.api_key_file {
        let secret = read_secret_file(key_setting, path)
            .map_err(|error| WorkerError::Setup(error.to_string()))?;
        let key = ApiKey::parse(secret.expose())
            .map_err(|error| WorkerError::setup(key_setting, error))?;
        settings.api_key = Some(key);
    }
    let http = client(
        ca_setting,
        is_https(&config.base_url),
        config.ca_file.as_deref(),
        Timeouts::from_secs(config.connect_timeout_secs, config.request_timeout_secs),
    )?;
    Ok((settings, http))
}

/// Whether a model may think first, and with how many tokens: one answer for every model.
fn reasoning(settings: &mut Settings, config: &CategorizerConfig) {
    settings.thinking = config.thinking;
    settings.reasoning_tokens = config.reasoning_tokens;
}

pub(crate) fn categorizer(config: &CategorizerConfig) -> Result<Categorizer, WorkerError> {
    let (mut settings, http) = endpoint(
        &config.endpoint,
        "categorizer.api_key_file",
        "categorizer.ca_file",
    )?;
    settings.max_tokens = config.max_tokens;
    reasoning(&mut settings, config);
    settings.max_retries = config.max_retries;
    settings.retry_backoff = Duration::from_millis(config.retry_backoff_ms);
    settings.concurrency = config.concurrency;
    settings.batch_size = config.batch_size;
    settings.batch_max_chars = config.batch_max_chars;
    Categorizer::new(http, settings).map_err(|error| WorkerError::setup("categorizer", error))
}
