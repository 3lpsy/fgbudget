use chrono::{DateTime, Duration, Utc};
use fgbudget_config::TokenExpiration;
use fgbudget_orm::DbConnection;
use fgbudget_orm::session::AuthMethod;
use fgbudget_queries::{
    NewSession, QueryError, delete_session, find_session, insert_session,
    prune_sessions_expired_before,
};

use crate::token::{hash_secret, new_secret};
use crate::{Actor, AuthError, Via};

/// How long an expired session is kept before it is swept, as upstream keeps it: until then its
/// token answers `token-expired`, afterwards it is unknown.
const EXPIRED_KEPT_SECONDS: i64 = 3600;

/// Why a presented token signs nobody in.
#[derive(Debug, thiserror::Error)]
pub enum SessionRefusal {
    /// No such session, or its user is disabled: the two look the same to a client.
    #[error("no such session")]
    NotFound,
    #[error("the session has expired")]
    Expired,
    #[error(transparent)]
    Query(#[from] QueryError),
}

/// Creates sessions and finds the user of a presented token. Nothing is cached: a deleted
/// session or a disabled user is refused by the next request.
#[derive(Clone)]
pub struct Sessions {
    db: DbConnection,
    expiration: TokenExpiration,
}

impl Sessions {
    pub fn new(db: DbConnection, expiration: TokenExpiration) -> Self {
        Self { db, expiration }
    }

    /// When a session made at `now` ends, by upstream's `token_expiration` rules for OpenID.
    /// `provider_expires_at` is when the provider's access token ends, if it said.
    pub fn expires_at(
        &self,
        provider_expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Option<DateTime<Utc>> {
        match self.expiration {
            TokenExpiration::Never => None,
            TokenExpiration::OpenidProvider => provider_expires_at,
            TokenExpiration::Seconds(seconds) => {
                Some(now + Duration::seconds(i64::try_from(seconds).unwrap_or(i64::MAX / 1000)))
            }
        }
    }

    /// Signs a user in and returns the token, the only time it exists outside the client. Long
    /// expired sessions are swept here, after every sign-in, as upstream does.
    pub async fn create(
        &self,
        user_id: &str,
        provider_expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Result<String, AuthError> {
        let token = new_secret()?;
        let session = NewSession {
            token_hash: hash_secret(&token),
            user_id: user_id.to_owned(),
            expires_at: self.expires_at(provider_expires_at, now),
            auth_method: AuthMethod::Openid,
        };
        insert_session(&self.db, session, now).await?;
        let cutoff = now - Duration::seconds(EXPIRED_KEPT_SECONDS);
        prune_sessions_expired_before(&self.db, cutoff).await?;
        Ok(token)
    }

    /// Ends one session, named by its stored hash, and says whether there was one.
    pub async fn end(&self, token_hash: &str) -> Result<bool, QueryError> {
        delete_session(&self.db, token_hash).await
    }

    /// The user a presented token acts for. A session is over at its end, not after it.
    pub async fn find(&self, token: &str, now: DateTime<Utc>) -> Result<Actor, SessionRefusal> {
        let Some((session, user)) = find_session(&self.db, &hash_secret(token)).await? else {
            return Err(SessionRefusal::NotFound);
        };
        if session.expires_at.is_some_and(|end| end <= now) {
            return Err(SessionRefusal::Expired);
        }
        let via = Via::Session {
            auth_method: session.auth_method,
            token_hash: session.token_hash,
            expires_at: session.expires_at,
        };
        Ok(Actor::new(user, via))
    }
}
