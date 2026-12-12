use url::Url;

use crate::InputError;

/// The protocol requires TLS for every request. A test build also takes plain HTTP to a
/// loopback address, so a fake server needs no certificate.
pub(crate) fn ensure_https(url: &Url) -> Result<(), InputError> {
    if url.scheme() == "https" && url.host_str().is_some_and(|host| !host.is_empty()) {
        return Ok(());
    }
    #[cfg(any(test, feature = "loopback-http"))]
    if is_loopback_http(url) {
        return Ok(());
    }
    Err(InputError::NotHttps)
}

#[cfg(any(test, feature = "loopback-http"))]
fn is_loopback_http(url: &Url) -> bool {
    let is_loopback = match url.host() {
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    };
    url.scheme() == "http" && is_loopback
}
