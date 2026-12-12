use axum::http::header::COOKIE;
use axum::http::{HeaderMap, HeaderValue, Method};
use chrono::{DateTime, Utc};
use fgbudget_auth::PublicUrl;

use super::own_request::{is_own_request, is_safe, is_same_origin};

/// The cookie's name on plain HTTP, where a browser refuses the `__Host-` prefix.
const PLAIN_NAME: &str = "fgbudget_session";
/// Its name over TLS. A browser keeps a `__Host-` cookie only with `Secure`, `Path=/` and no
/// `Domain`, so no sibling host and no plain-HTTP page can plant one.
const HOST_NAME: &str = "__Host-fgbudget_session";
const CLEAR_PLAIN: &str = "fgbudget_session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict";
const CLEAR_HOST: &str =
    "__Host-fgbudget_session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict; Secure";
/// 400 days, the longest a browser keeps any cookie: the life of one whose session never ends.
pub(super) const MAX_AGE_SECONDS: i64 = 400 * 24 * 60 * 60;
/// A session token or an API key: longer than this is not one.
const MAX_VALUE_BYTES: usize = 512;

/// What a request's `Cookie` headers say of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carried<'a> {
    Nothing,
    Token(&'a str),
    /// Sent twice, or not shaped like a token: it names nobody, and the answer clears it.
    Unusable,
}

/// The web UI's session cookie and the origin its requests come from, both decided once from
/// the server's public URL. The cookie is never readable by script and never sent cross-site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionCookie {
    is_secure: bool,
    /// The public URL's origin. `None` leaves each request's own `Host` to say.
    origin: Option<String>,
}

/// Whether a value is shaped like a credential, so it can sit in a cookie as it is.
fn is_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_VALUE_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte))
}

/// The `name=value` pairs of one `Cookie` header, as bytes: another cookie may hold anything.
fn pairs(header: &HeaderValue) -> impl Iterator<Item = (&[u8], &[u8])> {
    header
        .as_bytes()
        .split(|byte| *byte == b';')
        .filter_map(|pair| {
            let mut halves = pair.trim_ascii().splitn(2, |byte| *byte == b'=');
            Some((halves.next()?, halves.next()?))
        })
}

impl SessionCookie {
    /// `None` is a server with no `public_url`: a development or test server on plain HTTP.
    pub fn new(public_url: Option<&PublicUrl>) -> Self {
        // An origin that is not http(s) serializes as `null`, which a sandboxed page also sends.
        let origin = public_url
            .map(PublicUrl::origin)
            .filter(|origin| origin.starts_with("https://") || origin.starts_with("http://"));
        Self {
            is_secure: public_url.is_some_and(PublicUrl::is_https),
            origin,
        }
    }

    pub fn name(&self) -> &'static str {
        if self.is_secure {
            HOST_NAME
        } else {
            PLAIN_NAME
        }
    }

    /// The session a request carries in its cookies. Only this deployment's name is read.
    pub fn read<'a>(&self, headers: &'a HeaderMap) -> Carried<'a> {
        let name = self.name().as_bytes();
        let mut values = headers
            .get_all(COOKIE)
            .iter()
            .flat_map(pairs)
            .filter_map(|(key, value)| (key == name).then_some(value));
        match (values.next(), values.next()) {
            (None, _) => Carried::Nothing,
            (Some(value), None) => match std::str::from_utf8(value) {
                Ok(value) if is_token(value) => Carried::Token(value),
                _ => Carried::Unusable,
            },
            _ => Carried::Unusable,
        }
    }

    /// How long a browser keeps the cookie of a session that ends at `expires_at`: until
    /// then, and 400 days when it ends later or never.
    pub fn max_age(expires_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> i64 {
        let left = expires_at.map_or(MAX_AGE_SECONDS, |end| (end - now).num_seconds());
        left.clamp(1, MAX_AGE_SECONDS)
    }

    /// The `Set-Cookie` that hands the browser a credential. `None` for one that is not
    /// shaped like a token, which no cookie may carry.
    pub fn set(
        &self,
        token: &str,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> Option<HeaderValue> {
        if !is_token(token) {
            return None;
        }
        let (name, max_age) = (self.name(), Self::max_age(expires_at, now));
        let secure = if self.is_secure { "; Secure" } else { "" };
        let cookie =
            format!("{name}={token}; Max-Age={max_age}; Path=/; HttpOnly; SameSite=Strict{secure}");
        HeaderValue::from_str(&cookie).ok()
    }

    /// The `Set-Cookie` that takes it back: the same name and attributes, gone at once.
    pub fn clear(&self) -> HeaderValue {
        HeaderValue::from_static(if self.is_secure {
            CLEAR_HOST
        } else {
            CLEAR_PLAIN
        })
    }

    /// Whether a request came from the web UI's own pages: it carries `X-Fgbudget-Request: 1`,
    /// and its `Origin` and `Sec-Fetch-Site`, where a browser sent them, name this server.
    pub fn is_own_request(&self, headers: &HeaderMap) -> bool {
        is_own_request(self.origin.as_deref(), headers)
    }

    /// Whether a request's `Origin`, where a browser sent one, is this server's: what an
    /// endpoint no browser page should reach (`/mcp`) holds every request to.
    pub fn is_same_origin(&self, headers: &HeaderMap) -> bool {
        is_same_origin(self.origin.as_deref(), headers)
    }

    /// Whether a request that rides on the cookie may go on: one that only reads always,
    /// any other only from the web UI's own pages. The cookie is sent without being asked.
    pub(crate) fn is_admitted(&self, method: &Method, headers: &HeaderMap) -> bool {
        is_safe(method) || self.is_own_request(headers)
    }
}
