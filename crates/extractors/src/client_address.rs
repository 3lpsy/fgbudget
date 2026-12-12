use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, FromRef, FromRequestParts};
use axum::http::StatusCode;
use axum::http::request::Parts;

use crate::{ActualError, Authenticator};

/// The client a request came from: the address a front on loopback named, else the TCP peer.
/// The public sign-in routes count failures against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientAddress(pub IpAddr);

impl<S> FromRequestParts<S> for ClientAddress
where
    S: Send + Sync,
    Arc<Authenticator>: FromRef<S>,
{
    type Rejection = ActualError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Ok(ConnectInfo(peer)) =
            ConnectInfo::<SocketAddr>::from_request_parts(parts, state).await
        else {
            tracing::error!("request carries no peer address; the listener is misconfigured");
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            return Err(ActualError::new(status, "internal-error"));
        };
        let authenticator = Arc::<Authenticator>::from_ref(state);
        Ok(Self(
            authenticator.client_address(&parts.headers, peer.ip()),
        ))
    }
}
