use std::net::IpAddr;

use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use fgbudget_api_keys::{ApiKeys, KeyRefusal, is_api_key};
use fgbudget_auth::{Actor, ClientAddressHeader, SessionRefusal, Sessions};

use crate::Refusal;

/// Decides who a presented credential acts for. Built once at startup and shared by every
/// request.
pub struct Authenticator {
    sessions: Sessions,
    keys: ApiKeys,
    client_address_header: Option<ClientAddressHeader>,
}

impl Authenticator {
    pub fn new(sessions: Sessions, keys: ApiKeys) -> Self {
        Self {
            sessions,
            keys,
            client_address_header: None,
        }
    }

    /// Names the header a front on loopback writes the client's address into. Without it every
    /// client behind the front counts as the front's one address.
    pub fn with_client_address_header(mut self, header: ClientAddressHeader) -> Self {
        self.client_address_header = Some(header);
        self
    }

    /// The client a request came from: what the front on loopback named, else the TCP peer.
    pub fn client_address(&self, headers: &HeaderMap, peer: IpAddr) -> IpAddr {
        ClientAddressHeader::client(self.client_address_header.as_ref(), peer, headers)
    }

    /// The actor of one credential. One shaped like an API key is judged as a key and as
    /// nothing else; anything else is a session token.
    pub async fn authenticate(
        &self,
        credential: &str,
        client: IpAddr,
        now: DateTime<Utc>,
    ) -> Result<Actor, Refusal> {
        if is_api_key(credential) {
            return self.keys.verify(credential, client, now).await.map_err(
                |refusal| match refusal {
                    KeyRefusal::Unknown | KeyRefusal::Revoked => Refusal::Unknown,
                    KeyRefusal::TooManyFailures => Refusal::TooManyFailures,
                    KeyRefusal::Query(error) => Refusal::internal(&error),
                },
            );
        }
        self.sessions
            .find(credential, now)
            .await
            .map_err(|refusal| match refusal {
                SessionRefusal::NotFound => Refusal::Unknown,
                SessionRefusal::Expired => Refusal::Expired,
                SessionRefusal::Query(error) => Refusal::internal(&error),
            })
    }
}
