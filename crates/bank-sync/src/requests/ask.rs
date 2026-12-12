use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use chrono::{DateTime, Utc};
use fgbudget_queries::{bank_request_usage, record_bank_requests, reserve_bank_requests};
use fgbudget_simplefin::{AccessUrl, AccountSet, AccountsQuery, SimplefinError};

use crate::{BankSync, BankSyncError};

pub use fgbudget_bank_sync_api::RequestUsage;

/// Why a read of the bridge gave nothing: the server did not send it, or the bridge failed.
/// Boxed: the server's error is the rare and the large one.
#[derive(Debug)]
pub(crate) enum AskError {
    Server(Box<BankSyncError>),
    Bridge(SimplefinError),
}

impl From<SimplefinError> for AskError {
    fn from(error: SimplefinError) -> Self {
        Self::Bridge(error)
    }
}

/// How much of the day's requests a caller may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Share {
    Whole,
    /// Seeding runs at every worker start, so a restart loop must leave syncs their half.
    Half,
}

impl BankSync {
    fn request_limit(&self, share: Share) -> u32 {
        match share {
            Share::Whole => self.settings.max_daily_requests,
            Share::Half => (self.settings.max_daily_requests / 2).max(1),
        }
    }

    /// The one way a request carrying an access URL leaves this crate. Every request the read
    /// will send (one per window) is counted against the connection's rolling day first, all
    /// or none; a window the bridge then fails stays counted, which errs on the bridge's side.
    /// `within` is a shorter time to give each request than the client's own.
    pub(crate) async fn ask(
        &self,
        connection_id: &str,
        access: &AccessUrl,
        query: &AccountsQuery,
        share: Share,
        within: Option<Duration>,
        at: DateTime<Utc>,
    ) -> Result<AccountSet, AskError> {
        let wanted = self
            .client
            .request_count(query)
            .map_err(SimplefinError::from)?;
        let limit = self.request_limit(share);
        let reserved = reserve_bank_requests(&self.db, connection_id, wanted, limit, at).await;
        match reserved {
            Ok(None) => {
                let timeout = within.unwrap_or(self.client.request_timeout());
                let redirects = AtomicU32::new(0);
                let read = self
                    .client
                    .accounts_counted(access, query, timeout, &redirects);
                let answer = read.await;
                // A followed redirect is one more request the bridge saw: it is counted after
                // the fact, past the limit if it must be, so the day's count stays the bridge's.
                let extra = redirects.load(Ordering::Relaxed);
                if extra > 0 {
                    let counted = record_bank_requests(&self.db, connection_id, extra, at).await;
                    if let Err(error) = counted {
                        tracing::warn!(connection_id, %error, "followed redirects were not counted");
                    }
                }
                Ok(answer?)
            }
            Ok(Some(retry_at)) => {
                tracing::warn!(
                    connection_id,
                    wanted,
                    limit,
                    %retry_at,
                    "the bank bridge was not asked: the daily request limit is reached"
                );
                Err(AskError::Server(Box::new(BankSyncError::RequestLimit {
                    retry_at,
                })))
            }
            Err(error) => Err(AskError::Server(Box::new(error.into()))),
        }
    }

    /// How much of its day of requests a connection has used.
    pub async fn request_usage(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<RequestUsage, BankSyncError> {
        let usage = bank_request_usage(&self.db, connection_id, at).await?;
        Ok(RequestUsage {
            count: usage.count,
            last_at: usage.last_at,
            frees_at: usage.frees_at,
            limit: self.settings.max_daily_requests,
        })
    }
}
