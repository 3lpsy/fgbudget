use std::time::Duration;

use crate::store::StoreConfigError;

/// Where the inbound mail lands. Plain values; `Store::new` checks them all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreConfig {
    pub region: String,
    pub bucket: String,
    /// Empty, or ending in `/`. Only keys under it are ever listed, read or removed.
    pub prefix: String,
    /// Unset for AWS. Set for an S3-compatible store, which is then addressed path-style.
    pub endpoint: Option<String>,
    /// Where a handled message is moved. Unset: it is deleted.
    pub processed_prefix: Option<String>,
    /// Where a refused message is moved. Unset: it is deleted.
    pub rejected_prefix: Option<String>,
}

/// Bounds on one store. A run reads at most `page_size * max_pages` keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreLimits {
    pub request_timeout: Duration,
    /// The largest message `get` returns; SES itself stops at 40 MB.
    pub max_object_bytes: usize,
    pub page_size: u16,
    pub max_pages: u32,
}

impl Default for StoreLimits {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(30),
            max_object_bytes: 16 * 1024 * 1024,
            page_size: 100,
            max_pages: 10,
        }
    }
}

impl StoreLimits {
    pub(crate) fn ensure_valid(&self) -> Result<(), StoreConfigError> {
        if self.request_timeout.is_zero() {
            return Err(StoreConfigError::Limit("the request timeout is zero"));
        }
        if self.max_object_bytes == 0 {
            return Err(StoreConfigError::Limit("the object limit is zero"));
        }
        if !(1..=1000).contains(&self.page_size) {
            return Err(StoreConfigError::Limit("the page size is not 1 to 1000"));
        }
        if !(1..=100).contains(&self.max_pages) {
            return Err(StoreConfigError::Limit("the page count is not 1 to 100"));
        }
        Ok(())
    }
}
