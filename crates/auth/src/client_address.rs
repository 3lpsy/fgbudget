use std::net::IpAddr;

use axum::http::{HeaderMap, HeaderName};

#[derive(Debug, thiserror::Error)]
#[error("the client address header is not a valid HTTP header name")]
pub struct InvalidClientAddressHeader;

/// The header in which a front on loopback names the client it relays for, such as `X-Real-IP`.
#[derive(Debug, Clone)]
pub struct ClientAddressHeader(HeaderName);

impl ClientAddressHeader {
    pub fn new(name: &str) -> Result<Self, InvalidClientAddressHeader> {
        HeaderName::try_from(name.to_ascii_lowercase())
            .map(Self)
            .map_err(|_| InvalidClientAddressHeader)
    }

    /// The client a request came from: the address the front named when the TCP peer is
    /// loopback, else the peer. From any other peer the header is anyone's to forge.
    pub fn client(header: Option<&Self>, peer: IpAddr, headers: &HeaderMap) -> IpAddr {
        // A dual-stack listener reports an IPv4 peer as `::ffff:a.b.c.d`: one address, one form.
        let peer = peer.to_canonical();
        header
            .filter(|_| peer.is_loopback())
            .and_then(|header| header.named(headers))
            .unwrap_or(peer)
    }

    /// The last address of the one header line: the entry the front itself wrote. Two lines of
    /// the name mean something between the front and this server added one, so neither counts.
    fn named(&self, headers: &HeaderMap) -> Option<IpAddr> {
        let mut values = headers.get_all(&self.0).iter();
        let (value, None) = (values.next()?, values.next()) else {
            return None;
        };
        let last = value.to_str().ok()?.rsplit(',').next()?;
        last.trim().parse().ok().map(|ip: IpAddr| ip.to_canonical())
    }
}
