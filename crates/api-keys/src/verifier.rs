use std::net::IpAddr;

use chrono::{DateTime, Utc};
use fgbudget_auth::{Actor, FailureLimiter, Via};
use fgbudget_orm::{DbConnection, api_key};
use fgbudget_queries::{find_api_key_by_hash, touch_api_key};
use subtle::ConstantTimeEq;

use crate::KeyRefusal;
use crate::secret::{hash_of, shown};

/// `last_used_at` moves at most this often, so a key in steady use costs one write a minute.
const TOUCH_INTERVAL_SECONDS: i64 = 60;
const FAILURE_WINDOW_SECONDS: i64 = 60;
/// Failed attempts one address may make in a minute before they are answered as too many. A
/// client polling with a revoked key every second stays just inside it.
pub(crate) const MAX_FAILURES_PER_WINDOW: u32 = 60;

/// Checks presented keys against the stored ones. Nothing is cached: a revoked key is refused
/// by the next request.
pub struct ApiKeys {
    db: DbConnection,
    failures: FailureLimiter,
}

impl ApiKeys {
    pub fn new(db: DbConnection) -> Self {
        Self {
            db,
            failures: FailureLimiter::new(FAILURE_WINDOW_SECONDS, MAX_FAILURES_PER_WINDOW),
        }
    }

    /// The user a presented key acts for, when the key is stored, not revoked and its user is
    /// enabled. A valid key is never refused for the failures of others: behind a front every
    /// client may share one address.
    pub async fn verify(
        &self,
        presented: &str,
        client: IpAddr,
        now: DateTime<Utc>,
    ) -> Result<Actor, KeyRefusal> {
        let refusal = match self.find(presented).await? {
            Some((key, _)) if key.revoked_at.is_some() => KeyRefusal::Revoked,
            Some((key, user)) if user.enabled => {
                self.touch(&key, now).await;
                let via = Via::ApiKey {
                    id: key.id,
                    read_only: key.read_only,
                };
                return Ok(Actor::new(user, via));
            }
            _ => KeyRefusal::Unknown,
        };
        let failures = self.failures.record(client, now.timestamp());
        if failures <= MAX_FAILURES_PER_WINDOW {
            tracing::warn!(%client, key_prefix = shown(presented), reason = %refusal, "api key refused");
            return Err(refusal);
        }
        if failures == MAX_FAILURES_PER_WINDOW + 1 {
            tracing::warn!(%client, "too many failed api key attempts; the rest of this minute's are not logged");
        }
        Err(KeyRefusal::TooManyFailures)
    }

    async fn find(
        &self,
        presented: &str,
    ) -> Result<Option<(api_key::Model, fgbudget_orm::user::Model)>, KeyRefusal> {
        let Some(hash) = hash_of(presented) else {
            return Ok(None);
        };
        let found = find_api_key_by_hash(&self.db, &hash).await?;
        // The index only finds the row. This comparison decides, in time that does not depend
        // on how much of the hash matches.
        Ok(found.filter(|(key, _)| bool::from(key.key_hash.as_bytes().ct_eq(hash.as_bytes()))))
    }

    async fn touch(&self, key: &api_key::Model, now: DateTime<Utc>) {
        let is_recent = key
            .last_used_at
            .is_some_and(|at| (now - at).num_seconds() < TOUCH_INTERVAL_SECONDS);
        if is_recent {
            return;
        }
        // The request is still the key's to make when the note of it could not be written.
        if let Err(error) = touch_api_key(&self.db, key.id, now).await {
            tracing::warn!(%error, key_id = key.id, "could not record the api key's use");
        }
    }
}
