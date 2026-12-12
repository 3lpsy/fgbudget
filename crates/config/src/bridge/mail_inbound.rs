use std::path::PathBuf;

use super::mail::MailFile;
use super::paths::{path, word};
use super::senders::senders;
use crate::ConfigError;
use crate::env::Env;
use crate::urls::ensure_store_endpoint;

/// The bucket received mail is read from and who may send it: `[mail]`'s `s3_*` keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailInboundConfig {
    pub s3_bucket: String,
    pub s3_region: String,
    /// Empty, or ending in `/`. Only keys under it are listed, read or removed.
    pub s3_prefix: String,
    /// Unset for AWS. For an S3-compatible store: an https origin, or http to loopback.
    pub s3_endpoint: Option<String>,
    /// Where a handled message is moved. Unset: it is deleted.
    pub s3_processed_prefix: Option<String>,
    pub s3_rejected_prefix: Option<String>,
    pub s3_access_key_id: String,
    /// A file holding the secret access key on one line.
    pub s3_secret_key_file: PathBuf,
    pub s3_request_timeout_secs: u64,
    pub s3_connect_timeout_secs: u64,
    pub s3_page_size: u16,
    pub s3_max_pages: u32,
    pub s3_ca_file: Option<PathBuf>,
    pub max_message_bytes: usize,
    /// The only addresses mail is accepted from.
    pub allowed_senders: Vec<String>,
    /// Require the receiving server's spam, virus and DMARC verdicts.
    pub require_verdicts: bool,
    pub authserv_id: String,
}

/// `None` without `s3_bucket`; with it, region, key id, secret key file and senders too.
/// Every key is read either way, so a typo in one is caught.
pub(super) fn inbound(
    file: &mut MailFile,
    env: &Env,
) -> Result<Option<MailInboundConfig>, ConfigError> {
    let bucket = word(env, "FGBUDGET_MAIL_S3_BUCKET", file.s3_bucket.take())?;
    let region = word(env, "FGBUDGET_MAIL_S3_REGION", file.s3_region.take())?;
    let key_id = word(
        env,
        "FGBUDGET_MAIL_S3_ACCESS_KEY_ID",
        file.s3_access_key_id.take(),
    )?;
    let secret = path(
        env,
        "FGBUDGET_MAIL_S3_SECRET_KEY_FILE",
        file.s3_secret_key_file.take(),
    )?;
    let allowed_senders = senders(
        env,
        "FGBUDGET_MAIL_ALLOWED_SENDERS",
        file.allowed_senders.take(),
    )?;
    let endpoint = env.optional("FGBUDGET_MAIL_S3_ENDPOINT", file.s3_endpoint.take())?;
    let s3_endpoint = endpoint
        .map(|endpoint: String| ensure_store_endpoint("FGBUDGET_MAIL_S3_ENDPOINT", &endpoint))
        .transpose()?;
    let s3_prefix = env.setting(
        "FGBUDGET_MAIL_S3_PREFIX",
        file.s3_prefix.take(),
        "mail/".to_owned(),
    )?;
    let s3_processed_prefix = env.optional(
        "FGBUDGET_MAIL_S3_PROCESSED_PREFIX",
        file.s3_processed_prefix.take(),
    )?;
    let s3_rejected_prefix = env.optional(
        "FGBUDGET_MAIL_S3_REJECTED_PREFIX",
        file.s3_rejected_prefix.take(),
    )?;
    let s3_request_timeout_secs = env.number(
        "FGBUDGET_MAIL_S3_REQUEST_TIMEOUT_SECS",
        file.s3_request_timeout_secs,
        30,
        1..=600,
    )?;
    let s3_connect_timeout_secs = env.number(
        "FGBUDGET_MAIL_S3_CONNECT_TIMEOUT_SECS",
        file.s3_connect_timeout_secs,
        10,
        1..=120,
    )?;
    let s3_page_size = env.number(
        "FGBUDGET_MAIL_S3_PAGE_SIZE",
        file.s3_page_size,
        100,
        1..=1000,
    )?;
    let s3_max_pages = env.number("FGBUDGET_MAIL_S3_MAX_PAGES", file.s3_max_pages, 10, 1..=100)?;
    let s3_ca_file = path(env, "FGBUDGET_MAIL_S3_CA_FILE", file.s3_ca_file.take())?;
    let max_message_bytes = env.number(
        "FGBUDGET_MAIL_MAX_MESSAGE_BYTES",
        file.max_message_bytes,
        16 * 1024 * 1024,
        1024..=64 * 1024 * 1024,
    )?;
    let require_verdicts = env.setting(
        "FGBUDGET_MAIL_REQUIRE_VERDICTS",
        file.require_verdicts,
        true,
    )?;
    let authserv_id = word(env, "FGBUDGET_MAIL_AUTHSERV_ID", file.authserv_id.take())?
        .unwrap_or_else(|| "amazonses.com".to_owned());
    let Some(s3_bucket) = bucket else {
        return Ok(None);
    };
    let (Some(s3_region), Some(s3_access_key_id), Some(s3_secret_key_file), false) =
        (region, key_id, secret, allowed_senders.is_empty())
    else {
        return Err(ConfigError::new(
            "mail.s3_bucket needs s3_region, s3_access_key_id, s3_secret_key_file and \
             allowed_senders",
        ));
    };
    Ok(Some(MailInboundConfig {
        s3_bucket,
        s3_region,
        s3_prefix,
        s3_endpoint,
        s3_processed_prefix,
        s3_rejected_prefix,
        s3_access_key_id,
        s3_secret_key_file,
        s3_request_timeout_secs,
        s3_connect_timeout_secs,
        s3_page_size,
        s3_max_pages,
        s3_ca_file,
        max_message_bytes,
        allowed_senders,
        require_verdicts,
        authserv_id,
    }))
}
