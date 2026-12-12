use std::sync::atomic::AtomicU32;
use std::time::Duration;

use fgbudget_trace_context::{Operation, note_peer, note_upstream_code, operation_result};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, CONTENT_LENGTH};
use url::Url;

use crate::send::{day_of, host_of, loggable};
use crate::{AccessUrl, AccountSet, AccountsQuery, DateRange, InputError, Limits};
use crate::{SetupToken, SimplefinError};

// An access URL is a line of text; anything longer is not one.
const MAX_CLAIM_BYTES: usize = 4096;

/// Speaks SimpleFIN over an HTTP client the caller built, so trust roots, proxies and the
/// redirect policy are the caller's. It holds no credential: each call is given one.
#[derive(Debug, Clone)]
pub struct Client {
    pub(crate) http: reqwest::Client,
    pub(crate) limits: Limits,
}

impl Client {
    pub fn new(http: reqwest::Client, limits: Limits) -> Result<Self, InputError> {
        limits.ensure_valid()?;
        Ok(Self { http, limits })
    }

    /// Trades a setup token for its access URL. This works once per token: store the result
    /// before doing anything else, and tell the user when it is `ClaimRefused`.
    pub async fn claim(&self, token: &SetupToken) -> Result<AccessUrl, SimplefinError> {
        let request = self
            .http
            .post(token.claim_url().clone())
            .header(CONTENT_LENGTH, 0);
        // A claim's path is the token: a redirect of it is logged without its path.
        let peer_host = host_of(token.claim_url());
        let sent = async {
            note_peer(&peer_host, None);
            let hops = AtomicU32::new(0);
            let timeout = self.limits.request_timeout;
            self.send(request, MAX_CLAIM_BYTES, timeout, false, &hops)
                .await
        };
        let (status, body) = operation_result(Operation::SimplefinClaim, sent).await?;
        match status {
            StatusCode::FORBIDDEN => return Err(SimplefinError::ClaimRefused),
            status if !status.is_success() => return Err(SimplefinError::Status(status.as_u16())),
            _ => {}
        }
        let text = String::from_utf8(body)
            .map_err(|_| SimplefinError::BadAccessUrl(InputError::NotAUrl))?;
        AccessUrl::parse(&text).map_err(SimplefinError::BadAccessUrl)
    }

    /// The time one request is given when the caller names none.
    pub fn request_timeout(&self) -> Duration {
        self.limits.request_timeout
    }

    /// How many requests `accounts` sends for this read: one per window of its range. For a
    /// caller that counts requests against the bridge's daily limit before sending them.
    pub fn request_count(&self, query: &AccountsQuery) -> Result<u32, InputError> {
        let windows = query.windows(&self.limits)?;
        Ok(u32::try_from(windows.len()).unwrap_or(u32::MAX))
    }

    /// Reads `/accounts`. A range longer than the server allows is fetched window by window,
    /// oldest first and one request at a time, and joined into one answer.
    pub async fn accounts(
        &self,
        access: &AccessUrl,
        query: &AccountsQuery,
    ) -> Result<AccountSet, SimplefinError> {
        let timeout = self.limits.request_timeout;
        self.accounts_within(access, query, timeout).await
    }

    /// `accounts` with each request given `timeout` in place of the client's own: for a read
    /// a person waits on, which should give up long before a sync does.
    pub async fn accounts_within(
        &self,
        access: &AccessUrl,
        query: &AccountsQuery,
        timeout: Duration,
    ) -> Result<AccountSet, SimplefinError> {
        let hops = AtomicU32::new(0);
        self.accounts_counted(access, query, timeout, &hops).await
    }

    /// `accounts_within` that adds to `redirects` every redirect it followed, whether the read
    /// ends well or not: each is one more request the bridge saw, beyond `request_count`.
    pub async fn accounts_counted(
        &self,
        access: &AccessUrl,
        query: &AccountsQuery,
        timeout: Duration,
        redirects: &AtomicU32,
    ) -> Result<AccountSet, SimplefinError> {
        if timeout.is_zero() {
            return Err(InputError::Limit("the request timeout is zero").into());
        }
        let windows = query.windows(&self.limits)?;
        if let Some(range) = query.range {
            let span_days = (range.end() - range.start()) / 86_400;
            let windows = windows.len();
            // What is sent, never what comes back: dates, flags and counts.
            tracing::info!(
                windows,
                span_days,
                range_from = %day_of(range.start()),
                range_until = %day_of(range.end()),
                start_ts = range.start(),
                end_ts = range.end(),
                pending_asked = query.is_pending_included,
                protocol = query.version_words(),
                accounts_asked = query.accounts.len(),
                "SimpleFIN read of a date range"
            );
        }
        let mut merged: Option<AccountSet> = None;
        for window in windows {
            let set = self
                .accounts_once(access, query, window, timeout, redirects)
                .await?;
            merged = Some(match merged {
                Some(earlier) => earlier.merge(set),
                None => set,
            });
        }
        // `windows` never returns an empty list.
        merged.ok_or(SimplefinError::Input(InputError::DateRange))
    }

    async fn accounts_once(
        &self,
        access: &AccessUrl,
        query: &AccountsQuery,
        window: Option<DateRange>,
        timeout: Duration,
        redirects: &AtomicU32,
    ) -> Result<AccountSet, SimplefinError> {
        let mut url =
            Url::parse(&format!("{}/accounts", access.root())).map_err(|_| InputError::NotAUrl)?;
        let pairs = query.pairs(window);
        let (peer_host, peer_path) = (host_of(&url), url.path().to_owned());
        let query_shape = loggable(&pairs);
        tracing::debug!(peer_host, peer_path, query_shape, "SimpleFIN request");
        if !pairs.is_empty() {
            url.query_pairs_mut().extend_pairs(pairs);
        }
        // `basic_auth` marks the header sensitive, which keeps it out of reqwest's debug output.
        let request = self
            .http
            .get(url)
            .basic_auth(access.username(), Some(access.password()))
            .header(ACCEPT, "application/json");
        let max_bytes = self.limits.max_body_bytes;
        // The answer is read inside the unit, so its line names the peer and the bridge's code.
        let read = async {
            note_peer(&peer_host, Some(&peer_path));
            let sent = self.send(request, max_bytes, timeout, true, redirects);
            let (status, body) = sent.await?;
            match status {
                StatusCode::FORBIDDEN => return Err(SimplefinError::AccessRefused),
                StatusCode::PAYMENT_REQUIRED => return Err(SimplefinError::PaymentRequired),
                status if !status.is_success() => {
                    return Err(SimplefinError::Status(status.as_u16()));
                }
                _ => {}
            }
            // Only the position: serde's message can quote a value of the answer.
            let set: AccountSet =
                serde_json::from_slice(&body).map_err(|error| SimplefinError::Decode {
                    line: error.line(),
                    column: error.column(),
                })?;
            if let Some(code) = set.first_code() {
                note_upstream_code(code);
            }
            Ok(set)
        };
        operation_result(Operation::SimplefinAccounts, read).await
    }
}
