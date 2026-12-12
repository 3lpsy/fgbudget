use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_queries::{NewPendingRequest, insert_pending_request, take_pending_request};

use crate::AuthError;
use crate::token::new_secret;

/// How long the provider's sign-in page may take before the attempt is forgotten, as upstream.
pub const PENDING_SECONDS: i64 = 300;

/// A sign-in that is leaving for the provider. `state` goes with the browser; the verifier of
/// its PKCE challenge stays here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSignIn {
    pub state: String,
    pub code_verifier: String,
    pub return_url: String,
}

/// Starts a sign-in: a fresh `state` and verifier, kept with where the client wants to return.
pub async fn begin_sign_in(
    db: &DbConnection,
    return_url: &str,
    now: DateTime<Utc>,
) -> Result<PendingSignIn, AuthError> {
    let pending = PendingSignIn {
        state: new_secret()?,
        code_verifier: new_secret()?,
        return_url: return_url.to_owned(),
    };
    let request = NewPendingRequest {
        state: pending.state.clone(),
        code_verifier: pending.code_verifier.clone(),
        return_url: pending.return_url.clone(),
        expires_at: now + Duration::seconds(PENDING_SECONDS),
    };
    insert_pending_request(db, request, now).await?;
    Ok(pending)
}

/// The sign-in a `state` belongs to, once and only before its end.
pub async fn take_sign_in(
    db: &DbConnection,
    state: &str,
    now: DateTime<Utc>,
) -> Result<Option<PendingSignIn>, AuthError> {
    let found = take_pending_request(db, state, now).await?;
    Ok(found.map(|request| PendingSignIn {
        state: request.state,
        code_verifier: request.code_verifier,
        return_url: request.return_url,
    }))
}
