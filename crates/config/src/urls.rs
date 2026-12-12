use url::{Host, Url};

use crate::ConfigError;

const MAX_HEADER_NAME_BYTES: usize = 64;

/// Whether a URL is HTTPS, or plain HTTP to this host itself, where no network can read it.
pub fn is_https_or_loopback(url: &Url) -> bool {
    let is_loopback = match url.host() {
        Some(Host::Domain(name)) => name == "localhost",
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    };
    url.scheme() == "https" || (url.scheme() == "http" && is_loopback)
}

/// The origin clients reach the server at, such as `https://budget.example.com`: an HTTP or
/// HTTPS URL with a host and nothing after it.
pub(crate) fn ensure_public_url(value: &str) -> Result<String, ConfigError> {
    let refusal = || {
        ConfigError::new(
            "public_url must be an http or https origin, such as https://budget.example.com",
        )
    };
    let url = Url::parse(value).map_err(|_| refusal())?;
    let is_origin = matches!(url.scheme(), "http" | "https")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(url.path(), "" | "/")
        && url.query().is_none()
        && url.fragment().is_none();
    if !is_origin {
        return Err(refusal());
    }
    Ok(url.origin().ascii_serialization())
}

/// The provider's issuer or discovery URL: HTTPS, or HTTP on loopback, without credentials.
pub(crate) fn ensure_issuer(value: &str) -> Result<String, ConfigError> {
    let refusal = || {
        ConfigError::new(
            "openid.issuer must be an https URL (http only on loopback) without credentials",
        )
    };
    let url = Url::parse(value).map_err(|_| refusal())?;
    let is_usable = is_https_or_loopback(&url)
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none();
    if !is_usable {
        return Err(refusal());
    }
    Ok(url.to_string())
}

/// A header name as a front writes one, such as `X-Real-IP`.
pub(crate) fn ensure_header_name(value: &str) -> Result<(), ConfigError> {
    let is_name = (1..=MAX_HEADER_NAME_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if is_name {
        Ok(())
    } else {
        Err(ConfigError::new(
            "client_address_header must be a header name, such as X-Real-IP",
        ))
    }
}

/// The address of an S3-compatible store: an https origin, or http to a loopback address,
/// with nothing after the host. `key` names the setting in the error, which never quotes it.
pub(crate) fn ensure_store_endpoint(key: &str, value: &str) -> Result<String, ConfigError> {
    let refusal = || {
        ConfigError::new(format!(
            "{key} must be an https origin (http only to a loopback address) without \
             credentials, a path, a query or a fragment"
        ))
    };
    let value = value.trim();
    let url = Url::parse(value).map_err(|_| refusal())?;
    let is_loopback = match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    };
    let is_reachable = match url.scheme() {
        "https" => url.host_str().is_some_and(|host| !host.is_empty()),
        "http" => is_loopback,
        _ => false,
    };
    let is_bare = url.username().is_empty()
        && url.password().is_none()
        && matches!(url.path(), "" | "/")
        && url.query().is_none()
        && url.fragment().is_none();
    if !(is_reachable && is_bare) {
        return Err(refusal());
    }
    Ok(value.to_owned())
}
