/// Every variable whose value is a credential or the path of a file that holds one. `config
/// check` never prints these, and the logging tests check a field named for one is dropped.
pub const SECRET_VARIABLES: &[&str] = &[
    "FGBUDGET_ASSISTANT_API_KEY_FILE",
    "FGBUDGET_BANK_SYNC_KEY_FILE",
    "FGBUDGET_BANK_SYNC_SIMPLEFIN_SETUP_TOKEN_FILE",
    "FGBUDGET_CATEGORIZER_API_KEY_FILE",
    "FGBUDGET_MAIL_AI_API_KEY_FILE",
    "FGBUDGET_MAIL_S3_SECRET_KEY_FILE",
    "FGBUDGET_MCP_CONSENT_UPSTREAM_SECRET_FILE",
    "FGBUDGET_MCP_OAUTH_CLIENT_SECRET_FILE",
    "FGBUDGET_OPENID_CLIENT_SECRET_FILE",
    "FGBUDGET_RECEIPTS_MODEL_API_KEY_FILE",
    "FGBUDGET_RECEIPTS_S3_SECRET_KEY_FILE",
    "FGBUDGET_TRACING_HEADERS_FILE",
    "FGBUDGET_UI_RUM_CLIENT_TOKEN",
];

/// Words that mark a variable as a credential wherever they stand in its name.
const SECRET_PARTS: [&str; 6] = [
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "KEY",
    "HEADERS",
    "AUTHORIZATION",
];

/// Named with a credential's word without holding one: when a session ends.
const PLAIN: &[&str] = &["FGBUDGET_AUTH_TOKEN_EXPIRATION"];

/// Whether one part of a name, split at `_`, is a credential's word.
pub(crate) fn is_credential_name(name: &str) -> bool {
    name.split('_').any(|part| SECRET_PARTS.contains(&part))
}

/// Whether `config check` hides a setting's value: a credential by its name or by the list.
/// Where a secret lies is not told either, so the path of a secret file is hidden too.
pub(crate) fn is_secret_name(name: &str) -> bool {
    !PLAIN.contains(&name) && (is_credential_name(name) || SECRET_VARIABLES.contains(&name))
}
