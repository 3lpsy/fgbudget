use std::net::IpAddr;

use chrono::Utc;
use fgbudget_auth::begin_sign_in;
use fgbudget_handlers::AppState;
use fgbudget_utils::error_chain;

/// Why a sign-in could not leave for the provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeginError {
    /// No provider is configured: nobody can sign in.
    NotConfigured,
    /// The return URL is neither this server nor a local client.
    InvalidReturnUrl,
    /// The provider could not be reached or would not answer.
    Provider,
    /// The client address has failed, or started sign-ins, too often for now.
    RateLimited,
    /// Logged here, never sent.
    Internal,
}

/// Starts the one OpenID flow there is and answers the provider's URL to open. `return_url` is
/// where the session token is handed over; `None` is this server's own origin, for its web UI.
pub async fn begin(
    state: &AppState,
    client: IpAddr,
    return_url: Option<&str>,
) -> Result<String, BeginError> {
    let Some(openid) = &state.sign_in.openid else {
        return Err(BeginError::NotConfigured);
    };
    let origin = openid.public_url.origin();
    let return_url = return_url.unwrap_or(&origin);
    if !openid.public_url.is_valid_return_url(return_url) {
        return Err(BeginError::InvalidReturnUrl);
    }
    // Every start holds a place in the pending table until it ends, success or not.
    let (starts, now) = (&state.sign_in.starts, Utc::now().timestamp());
    if starts.is_limited(client, now) {
        return Err(BeginError::RateLimited);
    }
    starts.record(client, now);
    let pending = begin_sign_in(&state.db, return_url, Utc::now())
        .await
        .map_err(|error| {
            tracing::error!(error = %error_chain(&error), "request failed");
            BeginError::Internal
        })?;
    let url = openid
        .client
        .authorization_url(&pending.state, &pending.code_verifier)
        .await;
    url.map_err(|error| {
        tracing::warn!(%error, "the OpenID provider could not be used");
        BeginError::Provider
    })
}

/// `begin` for the web UI, under the same per-address failure limit as `/account/login`.
pub async fn begin_for_web(state: &AppState, client: IpAddr) -> Result<String, BeginError> {
    let limiter = &state.sign_in.limiter;
    if limiter.is_limited(client, Utc::now().timestamp()) {
        return Err(BeginError::RateLimited);
    }
    let result = begin(state, client, None).await;
    if result.is_err() {
        limiter.record(client, Utc::now().timestamp());
    }
    result
}
