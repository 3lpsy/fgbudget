use std::net::SocketAddr;

use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, FromRequestParts, Request};
use axum::http::Method;
use chrono::Utc;

use crate::credential::{BodyToken, body_token, header_credential, is_json};
use crate::{Authenticator, Carried, Refusal, SessionCookie};

/// What a route does with stored data, declared where the route is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// The route only reads when asked with GET or HEAD.
    Read,
    /// The route asks a service a question and changes nothing of a budget, whatever its
    /// method. Its handler sees read-only keys and keeps every side effect from them.
    Ask,
    /// The route changes something, whatever its method.
    Write,
}

/// A refusal, and whether the answer should take the session cookie back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    pub refusal: Refusal,
    /// The cookie was the credential and names no session: left alone, the browser would
    /// present it again with every request.
    pub is_stale_cookie: bool,
}

impl From<Refusal> for Refused {
    fn from(refusal: Refusal) -> Self {
        Self {
            refusal,
            is_stale_cookie: false,
        }
    }
}

/// Puts the request's `Actor` on it or refuses it; the credential is a JSON body's `token`,
/// else `x-actual-token`, else bearer, as upstream. The one place a read-only key is stopped:
/// only GET or HEAD of `Access::Read`, and `Access::Ask`, pass. With `cookie` (the API only) a
/// request may ride the UI's session cookie, and a change must be the UI's own.
pub async fn identify(
    authenticator: &Authenticator,
    access: Access,
    max_body_bytes: usize,
    cookie: Option<&SessionCookie>,
    request: Request,
) -> Result<Request, Refused> {
    let (mut parts, body) = request.into_parts();
    // Without the peer address the failure count has nobody to count against: fail closed.
    let Ok(ConnectInfo(peer)) =
        ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await
    else {
        tracing::error!("request carries no peer address; the listener is misconfigured");
        return Err(Refusal::Internal.into());
    };
    let client = authenticator.client_address(&parts.headers, peer.ip());
    let (in_body, body) = if is_json(&parts.headers) {
        let bytes = to_bytes(body, max_body_bytes)
            .await
            .map_err(|_| Refusal::BodyTooLarge)?;
        (body_token(&bytes), Body::from(bytes))
    } else {
        (BodyToken::Absent, body)
    };
    let named = match &in_body {
        BodyToken::Present(token) => Some(token.as_str()),
        BodyToken::Unusable => return Err(Refusal::Unknown.into()),
        BodyToken::Absent => header_credential(&parts.headers),
    };
    // A credential the request names wins. The cookie is sent unasked, so it only fills in.
    let carried = match (named, cookie) {
        (None, Some(cookie)) => cookie.read(&parts.headers),
        _ => Carried::Nothing,
    };
    let (credential, cookie) = match (named, carried) {
        (Some(credential), _) => (credential, None),
        (None, Carried::Token(credential)) => (credential, cookie),
        (None, Carried::Unusable) => return Err(stale(Refusal::Unknown)),
        (None, Carried::Nothing) => return Err(Refusal::Unknown.into()),
    };
    // Before the session is looked up: a forged request learns nothing of the cookie it rode on.
    if cookie.is_some_and(|cookie| !cookie.is_admitted(&parts.method, &parts.headers)) {
        return Err(Refusal::CrossSite.into());
    }
    let authenticated = authenticator.authenticate(credential, client, Utc::now());
    let actor = match (authenticated.await, cookie) {
        (Ok(actor), _) => actor,
        (Err(refusal), Some(_)) => return Err(stale(refusal)),
        (Err(refusal), None) => return Err(refusal.into()),
    };
    let is_open_to_readers = match access {
        Access::Read => matches!(parts.method, Method::GET | Method::HEAD),
        Access::Ask => true,
        Access::Write => false,
    };
    if actor.is_read_only() && !is_open_to_readers {
        return Err(Refusal::ReadOnly.into());
    }
    parts.extensions.insert(actor);
    Ok(Request::from_parts(parts, body))
}

/// A refusal of the cookie's own credential. Only one that says the session is gone clears it.
fn stale(refusal: Refusal) -> Refused {
    Refused {
        refusal,
        is_stale_cookie: matches!(refusal, Refusal::Unknown | Refusal::Expired),
    }
}
