use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts, Request};
use chrono::Utc;
use fgbudget_api_keys::is_api_key;

use crate::credential::bearer_credential;
use crate::{Authenticator, Refusal};

/// Authenticates a request that names an API key as `Authorization: Bearer`, and puts its
/// actor on it. Nothing else names the caller: no session token, no other header, no body and
/// no cookie, so a browser cannot carry a person's session in. A read-only key passes: the
/// route only asks questions, and its handler keeps every side effect from such a key.
pub async fn identify_key(
    authenticator: &Authenticator,
    request: Request,
) -> Result<Request, Refusal> {
    let (mut parts, body) = request.into_parts();
    // Without the peer address the failure count has nobody to count against: fail closed.
    let Ok(ConnectInfo(peer)) =
        ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await
    else {
        tracing::error!("request carries no peer address; the listener is misconfigured");
        return Err(Refusal::Internal);
    };
    let client = authenticator.client_address(&parts.headers, peer.ip());
    let mut explicit = parts.headers.get_all("x-api-key").iter();
    let key = match (
        explicit.next(),
        explicit.next(),
        parts
            .headers
            .contains_key(axum::http::header::AUTHORIZATION),
    ) {
        (Some(value), None, false) => value.to_str().ok(),
        (None, None, _) => bearer_credential(&parts.headers),
        _ => None,
    }
    .filter(|credential| is_api_key(credential));
    let Some(key) = key else {
        return Err(Refusal::Unknown);
    };
    let actor = authenticator.authenticate(key, client, Utc::now()).await?;
    parts.extensions.insert(actor);
    Ok(Request::from_parts(parts, body))
}
