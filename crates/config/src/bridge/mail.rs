use std::path::PathBuf;

use serde::Deserialize;

use super::mail_inbound::{MailInboundConfig, inbound};
use super::paths::word;
use crate::ConfigError;
use crate::env::Env;

/// The `[mail]` settings: received mail, matched to transactions or made into them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailConfig {
    /// Off: the reads answer empty, the writes are refused, nothing is taken in.
    pub enabled: bool,
    /// The budget file mail goes to. Unset: the only budget file, when there is one.
    pub budget_file: Option<String>,
    /// The address people forward mail to, shown on the mail page.
    pub address: Option<String>,
    /// Days either side of a message's date a transaction is looked for.
    pub match_window_days: u32,
    /// How far above the message's amount a transaction may be, in percent: a tip.
    pub match_tolerance_percent: u32,
    /// Days a message's text and attachments are kept; the record of it stays.
    pub retention_days: u32,
    /// Failed model readings of one message, while the model answers, before it waits.
    pub max_attempts: u32,
    /// The most messages one run takes in, and the most it reads again.
    pub max_per_run: u32,
    /// `None`: no bucket; only mail a person pastes.
    pub inbound: Option<MailInboundConfig>,
}

/// The `[mail]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MailFile {
    pub enabled: Option<bool>,
    pub budget_file: Option<String>,
    pub address: Option<String>,
    pub match_window_days: Option<u32>,
    pub match_tolerance_percent: Option<u32>,
    pub retention_days: Option<u32>,
    pub max_attempts: Option<u32>,
    pub max_per_run: Option<u32>,
    pub s3_bucket: Option<String>,
    pub s3_region: Option<String>,
    pub s3_prefix: Option<String>,
    pub s3_endpoint: Option<String>,
    pub s3_processed_prefix: Option<String>,
    pub s3_rejected_prefix: Option<String>,
    pub s3_access_key_id: Option<String>,
    pub s3_secret_key_file: Option<PathBuf>,
    pub s3_request_timeout_secs: Option<u64>,
    pub s3_connect_timeout_secs: Option<u64>,
    pub s3_page_size: Option<u16>,
    pub s3_max_pages: Option<u32>,
    pub s3_ca_file: Option<PathBuf>,
    pub max_message_bytes: Option<usize>,
    pub allowed_senders: Option<Vec<String>>,
    pub require_verdicts: Option<bool>,
    pub authserv_id: Option<String>,
}

fn is_file_id(id: &str) -> bool {
    id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

// Every key is read whether or not the feature is on, so a typo in one is caught either way.
pub(crate) fn resolve(mut file: MailFile, env: &Env) -> Result<MailConfig, ConfigError> {
    let enabled = env.setting("FGBUDGET_MAIL_ENABLED", file.enabled, false)?;
    let budget_file = word(env, "FGBUDGET_MAIL_BUDGET_FILE", file.budget_file.take())?;
    if budget_file.as_deref().is_some_and(|id| !is_file_id(id)) {
        return Err(ConfigError::new(
            "FGBUDGET_MAIL_BUDGET_FILE is not a budget file id",
        ));
    }
    let inbound = inbound(&mut file, env)?;
    Ok(MailConfig {
        enabled,
        budget_file,
        address: word(env, "FGBUDGET_MAIL_ADDRESS", file.address.take())?,
        match_window_days: env.number(
            "FGBUDGET_MAIL_MATCH_WINDOW_DAYS",
            file.match_window_days,
            7,
            0..=60,
        )?,
        match_tolerance_percent: env.number(
            "FGBUDGET_MAIL_MATCH_TOLERANCE_PERCENT",
            file.match_tolerance_percent,
            0,
            0..=100,
        )?,
        retention_days: env.number(
            "FGBUDGET_MAIL_RETENTION_DAYS",
            file.retention_days,
            90,
            1..=3650,
        )?,
        max_attempts: env.number("FGBUDGET_MAIL_MAX_ATTEMPTS", file.max_attempts, 5, 1..=100)?,
        max_per_run: env.number("FGBUDGET_MAIL_MAX_PER_RUN", file.max_per_run, 50, 1..=500)?,
        inbound: inbound.filter(|_| enabled),
    })
}
