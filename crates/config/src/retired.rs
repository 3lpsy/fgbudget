//! Settings that are retired: still accepted, so a deployment that sets them keeps starting,
//! and named at start, but they do nothing.

use std::collections::BTreeMap;

use crate::ConfigError;
use crate::env::Env;
use crate::report::Source;

/// The `[receipts]` keys and their variables. Received mail (`[mail]`) does what they did.
pub(crate) const RETIRED: [(&str, &str); 32] = [
    ("address", "FGBUDGET_RECEIPTS_ADDRESS"),
    ("allowed_senders", "FGBUDGET_RECEIPTS_ALLOWED_SENDERS"),
    ("authserv_id", "FGBUDGET_RECEIPTS_AUTHSERV_ID"),
    ("budget_file", "FGBUDGET_RECEIPTS_BUDGET_FILE"),
    ("enabled", "FGBUDGET_RECEIPTS_ENABLED"),
    ("match_tip_percent", "FGBUDGET_RECEIPTS_MATCH_TIP_PERCENT"),
    ("match_window_days", "FGBUDGET_RECEIPTS_MATCH_WINDOW_DAYS"),
    ("max_attempts", "FGBUDGET_RECEIPTS_MAX_ATTEMPTS"),
    ("max_message_bytes", "FGBUDGET_RECEIPTS_MAX_MESSAGE_BYTES"),
    ("model", "FGBUDGET_RECEIPTS_MODEL"),
    ("model_api_key_file", "FGBUDGET_RECEIPTS_MODEL_API_KEY_FILE"),
    ("model_base_url", "FGBUDGET_RECEIPTS_MODEL_BASE_URL"),
    ("model_ca_file", "FGBUDGET_RECEIPTS_MODEL_CA_FILE"),
    (
        "model_connect_timeout_secs",
        "FGBUDGET_RECEIPTS_MODEL_CONNECT_TIMEOUT_SECS",
    ),
    (
        "model_max_input_chars",
        "FGBUDGET_RECEIPTS_MODEL_MAX_INPUT_CHARS",
    ),
    ("model_max_tokens", "FGBUDGET_RECEIPTS_MODEL_MAX_TOKENS"),
    (
        "model_request_timeout_secs",
        "FGBUDGET_RECEIPTS_MODEL_REQUEST_TIMEOUT_SECS",
    ),
    ("require_verdicts", "FGBUDGET_RECEIPTS_REQUIRE_VERDICTS"),
    ("s3_access_key_id", "FGBUDGET_RECEIPTS_S3_ACCESS_KEY_ID"),
    ("s3_bucket", "FGBUDGET_RECEIPTS_S3_BUCKET"),
    ("s3_ca_file", "FGBUDGET_RECEIPTS_S3_CA_FILE"),
    (
        "s3_connect_timeout_secs",
        "FGBUDGET_RECEIPTS_S3_CONNECT_TIMEOUT_SECS",
    ),
    ("s3_endpoint", "FGBUDGET_RECEIPTS_S3_ENDPOINT"),
    ("s3_max_pages", "FGBUDGET_RECEIPTS_S3_MAX_PAGES"),
    ("s3_page_size", "FGBUDGET_RECEIPTS_S3_PAGE_SIZE"),
    ("s3_prefix", "FGBUDGET_RECEIPTS_S3_PREFIX"),
    (
        "s3_processed_prefix",
        "FGBUDGET_RECEIPTS_S3_PROCESSED_PREFIX",
    ),
    ("s3_region", "FGBUDGET_RECEIPTS_S3_REGION"),
    ("s3_rejected_prefix", "FGBUDGET_RECEIPTS_S3_REJECTED_PREFIX"),
    (
        "s3_request_timeout_secs",
        "FGBUDGET_RECEIPTS_S3_REQUEST_TIMEOUT_SECS",
    ),
    ("s3_secret_key_file", "FGBUDGET_RECEIPTS_S3_SECRET_KEY_FILE"),
    ("waiting_days", "FGBUDGET_RECEIPTS_WAITING_DAYS"),
];

/// The `[receipts]` table: its old keys with any value, and no other key.
pub(crate) type ReceiptsFile = BTreeMap<String, toml::Value>;

/// One retired setting that is set: its file key, its variable and where it was set.
pub(crate) type Retired = (&'static str, &'static str, Source);

/// The retired settings that are set, each once, the variable winning over the file as it
/// would for a live setting. A key the table never had is refused.
pub(crate) fn retired(file: &ReceiptsFile, env: &Env) -> Result<Vec<Retired>, ConfigError> {
    if let Some(unknown) = file
        .keys()
        .find(|key| !RETIRED.iter().any(|(old, _)| old == key))
    {
        return Err(ConfigError::new(format!(
            "receipts.{unknown} is not a setting; the [receipts] table is retired"
        )));
    }
    let source = |(key, variable): &(&str, &str)| {
        if env.get(variable).is_some() {
            Some(Source::Env)
        } else {
            file.contains_key(*key).then_some(Source::File)
        }
    };
    let set = RETIRED
        .iter()
        .filter_map(|pair| Some((pair.0, pair.1, source(pair)?)));
    Ok(set.collect())
}
