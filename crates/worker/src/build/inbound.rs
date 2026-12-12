use std::time::Duration;

use fgbudget_config::MailInboundConfig;
use fgbudget_receipts::message::{Allowlist, SenderPolicy};
use fgbudget_receipts::store::{Credentials, Store, StoreConfig, StoreLimits};

use super::http::{Timeouts, client, is_https};
use crate::WorkerError;

/// The mail bucket's client, its secret read from its file.
pub(crate) fn store(config: &MailInboundConfig) -> Result<Store, WorkerError> {
    let target = StoreConfig {
        region: config.s3_region.clone(),
        bucket: config.s3_bucket.clone(),
        prefix: config.s3_prefix.clone(),
        endpoint: config.s3_endpoint.clone(),
        processed_prefix: config.s3_processed_prefix.clone(),
        rejected_prefix: config.s3_rejected_prefix.clone(),
    };
    let limits = StoreLimits {
        request_timeout: Duration::from_secs(config.s3_request_timeout_secs),
        max_object_bytes: config.max_message_bytes,
        page_size: config.s3_page_size,
        max_pages: config.s3_max_pages,
    };
    let credentials = Credentials::from_file(&config.s3_access_key_id, &config.s3_secret_key_file)
        .map_err(|error| WorkerError::setup("mail.s3_secret_key_file", error))?;
    // AWS is always TLS; an S3-compatible endpoint says so in its URL.
    let tls = target.endpoint.as_deref().is_none_or(is_https);
    let timeouts = Timeouts::from_secs(
        config.s3_connect_timeout_secs,
        config.s3_request_timeout_secs,
    );
    let http = client(
        "mail.s3_ca_file",
        tls,
        config.s3_ca_file.as_deref(),
        timeouts,
    )?;
    Store::new(http, target, credentials, limits).map_err(|error| WorkerError::setup("mail", error))
}

/// Who may send mail to the bucket, and the verdicts their mail needs.
pub(crate) fn policy(config: &MailInboundConfig) -> Result<SenderPolicy, WorkerError> {
    let allowlist = Allowlist::new(&config.allowed_senders)
        .map_err(|error| WorkerError::setup("mail.allowed_senders", error))?;
    SenderPolicy::new(allowlist)
        .with_required_verdicts(config.require_verdicts)
        .with_authserv_id(&config.authserv_id)
        .map_err(|error| WorkerError::setup("mail.authserv_id", error))
}
