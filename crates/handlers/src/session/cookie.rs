use std::net::IpAddr;

use axum::http::{HeaderMap, HeaderValue};
use chrono::Utc;
use fgbudget_auth::Via;
use fgbudget_extractors::{Authenticator, Refusal, SessionCookie, header_credential};
use fgbudget_wire_meta::ApiError;

/// Moves the credential a page was just handed into the session cookie: the `Set-Cookie` to
/// answer with. The credential is read from the headers only and judged as every route's is.
/// The cookie lives as long as the session, and 400 days for one that never ends or a key.
pub async fn handle(
    authenticator: &Authenticator,
    cookie: &SessionCookie,
    headers: &HeaderMap,
    client: IpAddr,
) -> Result<HeaderValue, ApiError> {
    // Only the web UI's own page is given a cookie, so no other site can sign a browser in.
    if !cookie.is_own_request(headers) {
        return Err(Refusal::CrossSite.into_api());
    }
    let credential = header_credential(headers).ok_or_else(|| Refusal::Unknown.into_api())?;
    let now = Utc::now();
    let actor = authenticator
        .authenticate(credential, client, now)
        .await
        .map_err(Refusal::into_api)?;
    let expires_at = match &actor.via {
        Via::Session { expires_at, .. } => *expires_at,
        Via::ApiKey { .. } | Via::OAuth { .. } => None,
        Via::McpGrant { .. } => return Err(Refusal::Unknown.into_api()),
    };
    let set = cookie
        .set(credential, expires_at, now)
        .ok_or_else(|| Refusal::Unknown.into_api())?;
    tracing::info!(user_id = %actor.user_id, "session cookie set");
    Ok(set)
}
