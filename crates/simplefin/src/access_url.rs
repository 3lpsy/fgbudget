use std::fmt;

use percent_encoding::percent_decode_str;
use url::Url;

use crate::InputError;
use crate::https::ensure_https;

/// A claimed access URL: the server root with Basic credentials inside. It is the long-lived
/// credential for a user's bank data, so it never prints; `expose_secret` is for storing it.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessUrl {
    secret: String,
    root: String,
    username: String,
    password: String,
}

impl AccessUrl {
    /// https, a user name and a password, no query and no fragment. A sub-path is kept.
    pub fn parse(value: &str) -> Result<Self, InputError> {
        let secret = value.trim();
        let mut url = Url::parse(secret).map_err(|_| InputError::NotAUrl)?;
        ensure_https(&url)?;
        if url.query().is_some() || url.fragment().is_some() {
            return Err(InputError::QueryOrFragment);
        }
        let username = decode(url.username())?;
        let password = decode(url.password().unwrap_or_default())?;
        if username.is_empty() || password.is_empty() {
            return Err(InputError::MissingCredentials);
        }
        // Neither setter fails on a URL with a host, which https guarantees.
        let _ = url.set_username("");
        let _ = url.set_password(None);
        Ok(Self {
            secret: secret.to_owned(),
            root: url.as_str().trim_end_matches('/').to_owned(),
            username,
            password,
        })
    }

    /// The whole URL with its credentials, for the caller's secret store and nothing else.
    pub fn expose_secret(&self) -> &str {
        &self.secret
    }

    pub(crate) fn root(&self) -> &str {
        &self.root
    }

    pub(crate) fn username(&self) -> &str {
        &self.username
    }

    pub(crate) fn password(&self) -> &str {
        &self.password
    }
}

fn decode(part: &str) -> Result<String, InputError> {
    percent_decode_str(part)
        .decode_utf8()
        .map(|text| text.into_owned())
        .map_err(|_| InputError::CredentialEncoding)
}

impl fmt::Debug for AccessUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessUrl(redacted)")
    }
}
