//! Redirects of the bridge: which are followed, and what may be said about one. The bridge's
//! guide expects a client to follow them. A target can carry a credential in its user part or
//! its query, so only its scheme, host, port and path are ever logged.

use reqwest::header::HeaderValue;
use reqwest::{Method, StatusCode};
use url::{Host, Url};

use crate::SimplefinError;
use crate::https::ensure_https;

/// Where a redirect points, as far as a log may hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    /// The same scheme, host and port as the request that was answered.
    pub is_same_origin: bool,
}

/// Whether this status asks for the same request at another URL. 307 and 308 keep the method;
/// the older ones do only for a GET.
pub(crate) fn is_followable(status: StatusCode, method: &Method) -> bool {
    match status.as_u16() {
        307 | 308 => true,
        301..=303 => method == Method::GET,
        _ => false,
    }
}

fn resolved(asked: &Url, location: Option<&HeaderValue>) -> Option<Url> {
    asked.join(location?.to_str().ok()?).ok()
}

/// Reads a `Location` against the URL that was asked, as a browser would resolve it. None
/// when it is absent or not a URL.
pub(crate) fn target(asked: &Url, location: Option<&HeaderValue>) -> Option<Target> {
    let to = resolved(asked, location)?;
    Some(Target {
        scheme: to.scheme().to_owned(),
        host: to.host_str()?.to_owned(),
        port: to.port_or_known_default(),
        path: to.path().to_owned(),
        is_same_origin: to.origin() == asked.origin(),
    })
}

/// The domain a named host sits in: its name without the first label, when at least two
/// whole labels remain, so a host needs three. Never an IP address; a trailing dot is not a
/// label. Hosts arrive lowercased from `Url`.
fn parent(url: &Url) -> Option<&str> {
    let Some(Host::Domain(name)) = url.host() else {
        return None;
    };
    let name = name.strip_suffix('.').unwrap_or(name);
    let (first, rest) = name.split_once('.')?;
    let is_whole = !first.is_empty() && rest.split('.').all(|label| !label.is_empty());
    (is_whole && rest.contains('.')).then_some(rest)
}

/// Whether `first`'s credential may follow to `to`: the same origin, or with `siblings` an
/// https host of the same parent domain (a bridge may claim on one host, serve on another).
/// With no public-suffix list, a three-label host under a two-label suffix counts its
/// neighbours as siblings; such a bridge turns `siblings` off.
pub(crate) fn is_allowed(first: &Url, to: &Url, siblings: bool) -> bool {
    if to.origin() == first.origin() {
        return true;
    }
    if !siblings {
        return false;
    }
    let is_https = first.scheme() == "https" && to.scheme() == "https";
    is_https
        && to.port_or_known_default() == Some(443)
        && parent(first).is_some_and(|domain| parent(to) == Some(domain))
}

/// The URL to ask next after a redirect of a request first made for `first`, or why not.
pub(crate) fn next(
    first: &Url,
    asked: &Url,
    location: Option<&HeaderValue>,
    siblings: bool,
) -> Result<Url, SimplefinError> {
    let mut to = resolved(asked, location).ok_or(SimplefinError::RedirectUnreadable)?;
    let host = to.host_str().unwrap_or_default().to_owned();
    if ensure_https(&to).is_err() || !is_allowed(first, &to, siblings) {
        return Err(SimplefinError::RedirectElsewhere(host));
    }
    // The credential travels in a header; a user part in the target is dropped.
    let _ = to.set_username("");
    let _ = to.set_password(None);
    to.set_fragment(None);
    Ok(to)
}

/// Logs a redirect and whether it is followed. `is_path_logged` is false for a claim, whose
/// path is the one-time token.
pub(crate) fn note(
    status: u16,
    asked: &Url,
    location: Option<&HeaderValue>,
    is_path_logged: bool,
    followed: bool,
) {
    let peer_host = asked.host_str().unwrap_or_default();
    match target(asked, location) {
        Some(to) => {
            let path = if is_path_logged {
                to.path.as_str()
            } else {
                "(not logged)"
            };
            tracing::warn!(
                status,
                peer_host,
                redirect_scheme = %to.scheme,
                redirect_host = %to.host,
                redirect_port = to.port,
                redirect_path = path,
                same_origin = to.is_same_origin,
                followed,
                "SimpleFIN answered with a redirect"
            );
        }
        None => tracing::warn!(
            status,
            peer_host,
            followed = false,
            "SimpleFIN answered with a redirect without a readable Location"
        ),
    }
}
