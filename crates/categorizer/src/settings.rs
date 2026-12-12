use std::fmt;
use std::time::Duration;

use url::{Host, Url};

use crate::InputError;

/// The base URL of an OpenAI-compatible server; `/v1/chat/completions` is appended. https, or
/// plain http to a loopback address for a model server on the same host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint(String);

impl Endpoint {
    pub fn parse(value: &str) -> Result<Self, InputError> {
        let url = Url::parse(value.trim()).map_err(|_| InputError::NotAUrl)?;
        let is_loopback = match url.host() {
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            _ => false,
        };
        match url.scheme() {
            "https" if url.host_str().is_some_and(|host| !host.is_empty()) => {}
            "http" if is_loopback => {}
            _ => return Err(InputError::NotHttps),
        }
        let has_credentials = !url.username().is_empty() || url.password().is_some();
        if has_credentials || url.query().is_some() || url.fragment().is_some() {
            return Err(InputError::EndpointExtras);
        }
        Ok(Self(url.as_str().trim_end_matches('/').to_owned()))
    }

    pub(crate) fn completions_url(&self) -> String {
        format!("{}/v1/chat/completions", self.0)
    }
}

/// The bearer key of the model endpoint. It never prints.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Surrounding whitespace is dropped: a key file usually ends in a newline.
    pub fn parse(value: &str) -> Result<Self, InputError> {
        let value = value.trim();
        if value.is_empty() || !value.chars().all(|c| c.is_ascii_graphic()) {
            return Err(InputError::ApiKey);
        }
        Ok(Self(value.to_owned()))
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(redacted)")
    }
}

/// Where the model is and how hard to try. `Settings::new` fills the defaults for a small
/// local model; `Categorizer::new` checks the whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub endpoint: Endpoint,
    pub model: String,
    pub api_key: Option<ApiKey>,
    /// For one attempt. A local server may load the model first, which takes a while.
    pub request_timeout: Duration,
    /// For the answer to one category; a receipt gets this plus a share per line.
    pub max_tokens: u32,
    /// Let a reasoning model think first. Off, the request tells its chat template not to.
    pub thinking: bool,
    /// Added to every question's token budget while `thinking` is on.
    pub reasoning_tokens: u32,
    /// Extra attempts after a transport error. A status, a timeout or a bad reply is final.
    pub max_retries: u32,
    /// The first wait before a resend; it doubles each time, up to a cap, with jitter.
    pub retry_backoff: Duration,
    /// Requests in flight at once during a batch.
    pub concurrency: usize,
    /// Transactions one request asks about. 1 asks about each alone.
    pub batch_size: usize,
    /// The most characters of transaction data one request carries.
    pub batch_max_chars: usize,
}

impl Settings {
    pub fn new(endpoint: Endpoint, model: &str) -> Self {
        Self {
            endpoint,
            model: model.trim().to_owned(),
            api_key: None,
            request_timeout: Duration::from_secs(120),
            max_tokens: 96,
            thinking: false,
            reasoning_tokens: 1024,
            max_retries: 2,
            retry_backoff: Duration::from_millis(500),
            concurrency: 2,
            batch_size: 1,
            batch_max_chars: 6_000,
        }
    }

    /// What a first request may spend on an answer of `answer_tokens`.
    pub(crate) fn token_budget(&self, answer_tokens: u32) -> u32 {
        if self.thinking {
            answer_tokens.saturating_add(self.reasoning_tokens)
        } else {
            answer_tokens
        }
    }

    pub(crate) fn ensure_valid(&self) -> Result<(), InputError> {
        let is_model = !self.model.is_empty()
            && self.model.len() <= 128
            && self.model.chars().all(|c| c.is_ascii_graphic());
        if !is_model {
            return Err(InputError::Model);
        }
        if self.request_timeout.is_zero() {
            return Err(InputError::Setting("the request timeout is zero"));
        }
        if !(16..=1024).contains(&self.max_tokens) {
            return Err(InputError::Setting("max tokens is not 16 to 1024"));
        }
        if !(64..=8192).contains(&self.reasoning_tokens) {
            return Err(InputError::Setting("reasoning tokens is not 64 to 8192"));
        }
        if self.max_retries > 5 {
            return Err(InputError::Setting("more than 5 retries"));
        }
        if !(1..=16).contains(&self.concurrency) {
            return Err(InputError::Setting("concurrency is not 1 to 16"));
        }
        if !(1..=50).contains(&self.batch_size) {
            return Err(InputError::Setting("the batch size is not 1 to 50"));
        }
        if !(500..=100_000).contains(&self.batch_max_chars) {
            return Err(InputError::Setting(
                "the batch data limit is not 500 to 100000 characters",
            ));
        }
        Ok(())
    }
}
