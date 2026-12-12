use std::time::Duration;

use crate::InputError;

/// Bounds on one client. The defaults follow the SimpleFIN Bridge's published limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// For one request, on top of whatever the supplied HTTP client enforces.
    pub request_timeout: Duration,
    pub max_body_bytes: usize,
    /// The longest span one `/accounts` request may cover; the Bridge allows 90 days.
    pub max_range_days: u32,
    /// The most requests one fetch may split into; the Bridge expects about 24 a day in all.
    pub max_windows: u32,
    /// The most redirects one request follows, 0 to 5. 0 follows none.
    pub max_redirects: u32,
    /// Whether a redirect may leave the origin for another https host of the same parent
    /// domain. Off, only the origin first asked is followed.
    pub is_sibling_redirect_followed: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(60),
            max_body_bytes: 16 * 1024 * 1024,
            max_range_days: 90,
            max_windows: 8,
            max_redirects: 3,
            is_sibling_redirect_followed: true,
        }
    }
}

impl Limits {
    pub(crate) fn ensure_valid(&self) -> Result<(), InputError> {
        if self.request_timeout.is_zero() {
            return Err(InputError::Limit("the request timeout is zero"));
        }
        if self.max_body_bytes == 0 {
            return Err(InputError::Limit("the body limit is zero"));
        }
        if !(1..=366).contains(&self.max_range_days) {
            return Err(InputError::Limit("the range is not 1 to 366 days"));
        }
        if !(1..=24).contains(&self.max_windows) {
            return Err(InputError::Limit("the window count is not 1 to 24"));
        }
        if self.max_redirects > 5 {
            return Err(InputError::Limit("more than 5 redirects"));
        }
        Ok(())
    }
}
