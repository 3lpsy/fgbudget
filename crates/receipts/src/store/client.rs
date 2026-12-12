use fgbudget_trace_context::{Operation, operation_result};
use reqwest::Method;

use crate::store::key::{ensure_key, ensure_prefix, file_name};
use crate::store::listing::{Page, parse_page};
use crate::store::request::{Call, ensure_success, send};
use crate::store::sigv4::canonical_query;
use crate::store::target::Target;
use crate::store::{Credentials, Listing, StoreConfig, StoreConfigError, StoreError, StoreLimits};

// A listing page of 1000 long keys stays well under this.
const MAX_LISTING_BYTES: usize = 4 * 1024 * 1024;
// A copy or delete answers with a few lines of XML or nothing.
const MAX_ANSWER_BYTES: usize = 64 * 1024;

/// How a message ended, which decides where `Store::finish` puts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Processed,
    Rejected,
}

/// Reads the inbound mail bucket over an HTTP client the caller built, so trust roots and the
/// redirect policy are the caller's. Every key it touches is under the configured prefix.
#[derive(Debug, Clone)]
pub struct Store {
    http: reqwest::Client,
    target: Target,
    credentials: Credentials,
    limits: StoreLimits,
    prefix: String,
    processed_prefix: Option<String>,
    rejected_prefix: Option<String>,
}

impl Store {
    pub fn new(
        http: reqwest::Client,
        config: StoreConfig,
        credentials: Credentials,
        limits: StoreLimits,
    ) -> Result<Self, StoreConfigError> {
        limits.ensure_valid()?;
        let target = Target::new(&config)?;
        ensure_prefix(&config.prefix)?;
        Ok(Self {
            http,
            target,
            credentials,
            limits,
            processed_prefix: destination(config.processed_prefix, &config.prefix)?,
            rejected_prefix: destination(config.rejected_prefix, &config.prefix)?,
            prefix: config.prefix,
        })
    }

    /// The objects waiting under the prefix, at most `page_size * max_pages` of them.
    pub async fn list(&self) -> Result<Listing, StoreError> {
        let mut listing = Listing::default();
        let mut token: Option<String> = None;
        for _ in 0..self.limits.max_pages {
            let page = self.list_page(token.as_deref()).await?;
            listing.objects.extend(page.objects);
            listing.skipped += page.skipped;
            token = page.next_token;
            if token.is_none() {
                return Ok(listing);
            }
        }
        listing.is_truncated = true;
        Ok(listing)
    }

    /// One raw message, refused with `TooLarge` beyond `max_object_bytes`.
    pub async fn get(&self, key: &str) -> Result<Vec<u8>, StoreError> {
        ensure_key(key, &self.prefix)?;
        let call = self.object_call(Method::GET, key, self.limits.max_object_bytes);
        let (status, body) = operation_result(Operation::StorageGet, self.send(call)).await?;
        ensure_success(status)?;
        Ok(body)
    }

    pub async fn delete(&self, key: &str) -> Result<(), StoreError> {
        ensure_key(key, &self.prefix)?;
        let call = self.object_call(Method::DELETE, key, MAX_ANSWER_BYTES);
        let (status, _) = operation_result(Operation::StorageDelete, self.send(call)).await?;
        ensure_success(status)
    }

    /// Takes a handled message out of the inbound prefix, so no later listing returns it: moved
    /// to the outcome's prefix when one is configured, deleted otherwise.
    pub async fn finish(&self, key: &str, outcome: Outcome) -> Result<(), StoreError> {
        ensure_key(key, &self.prefix)?;
        let destination = match outcome {
            Outcome::Processed => &self.processed_prefix,
            Outcome::Rejected => &self.rejected_prefix,
        };
        if let Some(prefix) = destination {
            self.copy(key, &format!("{prefix}{}", file_name(key)))
                .await?;
        }
        self.delete(key).await
    }

    async fn list_page(&self, token: Option<&str>) -> Result<Page, StoreError> {
        let page_size = self.limits.page_size.to_string();
        let mut pairs = vec![
            ("list-type", "2"),
            ("max-keys", page_size.as_str()),
            ("prefix", self.prefix.as_str()),
        ];
        if let Some(token) = token {
            pairs.push(("continuation-token", token));
        }
        let call = Call {
            method: Method::GET,
            path: self.target.bucket_path(),
            query: canonical_query(&pairs),
            copy_source: None,
            max_bytes: MAX_LISTING_BYTES,
        };
        let (status, body) = operation_result(Operation::StorageList, self.send(call)).await?;
        ensure_success(status)?;
        parse_page(&body, &self.prefix)
    }

    async fn copy(&self, from: &str, to: &str) -> Result<(), StoreError> {
        let mut call = self.object_call(Method::PUT, to, MAX_ANSWER_BYTES);
        call.copy_source = Some(self.target.copy_source(from));
        let (status, body) = operation_result(Operation::StorageCopy, self.send(call)).await?;
        ensure_success(status)?;
        // A copy can fail after its 200 was sent; only the result element says it finished.
        if String::from_utf8_lossy(&body).contains("<CopyObjectResult") {
            Ok(())
        } else {
            Err(StoreError::Malformed("the copy did not complete"))
        }
    }

    fn object_call(&self, method: Method, key: &str, max_bytes: usize) -> Call {
        Call {
            method,
            path: self.target.object_path(key),
            query: String::new(),
            copy_source: None,
            max_bytes,
        }
    }

    async fn send(&self, call: Call) -> Result<(reqwest::StatusCode, Vec<u8>), StoreError> {
        let timeout = self.limits.request_timeout;
        send(&self.http, &self.target, &self.credentials, timeout, call).await
    }
}

// A destination inside the inbound prefix would be listed, and handled, again.
fn destination(prefix: Option<String>, inbound: &str) -> Result<Option<String>, StoreConfigError> {
    let Some(prefix) = prefix.filter(|prefix| !prefix.trim().is_empty()) else {
        return Ok(None);
    };
    ensure_prefix(&prefix)?;
    if prefix.starts_with(inbound) {
        return Err(StoreConfigError::Prefix(
            "a destination is inside the inbound prefix",
        ));
    }
    Ok(Some(prefix))
}
