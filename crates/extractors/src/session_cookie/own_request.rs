//! The check that stands between the session cookie and cross-site request forgery. A browser
//! sends the cookie on its own; these headers are what another site's page cannot produce.
use axum::http::header::{HOST, ORIGIN};
use axum::http::{HeaderMap, Method};

/// The header the web UI adds to every request. A page of another origin cannot add it
/// without a preflight, which this server never grants.
pub const REQUEST_HEADER: &str = "x-fgbudget-request";
const SEC_FETCH_SITE: &str = "sec-fetch-site";

/// One header as a request sent it.
enum Sent<'a> {
    Absent,
    Once(&'a str),
    /// Sent twice or not text: it says nothing that can be trusted.
    Unusable,
}

fn sent<'a>(headers: &'a HeaderMap, name: &str) -> Sent<'a> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => Sent::Absent,
        (Some(value), None) => value.to_str().map_or(Sent::Unusable, Sent::Once),
        _ => Sent::Unusable,
    }
}

/// A method that changes nothing, which no forged request gains anything by.
pub(crate) fn is_safe(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Whether `origin` is the server's own: the public URL's when one is configured, else the
/// request's `Host` over either scheme, since a front may have spoken TLS for the server.
fn is_own_origin(public_origin: Option<&str>, origin: &str, headers: &HeaderMap) -> bool {
    if let Some(own) = public_origin {
        return origin == own;
    }
    let Sent::Once(host) = sent(headers, HOST.as_str()) else {
        return false;
    };
    let authority = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"));
    authority.is_some_and(|authority| !host.is_empty() && authority.eq_ignore_ascii_case(host))
}

/// Whether `Origin`, where a browser sent it, names this server and no other.
pub(crate) fn is_same_origin(public_origin: Option<&str>, headers: &HeaderMap) -> bool {
    match sent(headers, ORIGIN.as_str()) {
        Sent::Absent => true,
        Sent::Once(origin) => is_own_origin(public_origin, origin, headers),
        Sent::Unusable => false,
    }
}

/// Whether a request came from the web UI's own pages: the marker header says `1`, and
/// `Origin` and `Sec-Fetch-Site`, where a browser sent them, name this server and no other.
pub(crate) fn is_own_request(public_origin: Option<&str>, headers: &HeaderMap) -> bool {
    let has_marker = matches!(sent(headers, REQUEST_HEADER), Sent::Once("1"));
    let has_own_origin = is_same_origin(public_origin, headers);
    let is_same_site = match sent(headers, SEC_FETCH_SITE) {
        Sent::Absent => true,
        Sent::Once(site) => site == "same-origin",
        Sent::Unusable => false,
    };
    has_marker && has_own_origin && is_same_site
}
