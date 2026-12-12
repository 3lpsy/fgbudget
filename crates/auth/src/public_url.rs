use url::Url;

const CALLBACK_PATH: &str = "/openid/callback";
const MAX_RETURN_URL_BYTES: usize = 2048;

#[derive(Debug, thiserror::Error)]
#[error("the public URL is not a URL with a host")]
pub struct InvalidPublicUrl;

/// The origin clients reach the server at, upstream's `server_hostname`. The OpenID redirect
/// URI and the check on where a sign-in may return are built from it, never from a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicUrl(Url);

impl PublicUrl {
    pub fn parse(value: &str) -> Result<Self, InvalidPublicUrl> {
        let url = Url::parse(value).map_err(|_| InvalidPublicUrl)?;
        url.host_str().ok_or(InvalidPublicUrl)?;
        Ok(Self(url))
    }

    /// The redirect URI to register with the provider and to send with every sign-in.
    pub fn callback(&self) -> String {
        let mut callback = self.0.clone();
        callback.set_path(CALLBACK_PATH);
        callback.to_string()
    }

    /// The origin itself, without a trailing slash: where the web UI's own sign-in returns.
    pub fn origin(&self) -> String {
        self.0.origin().ascii_serialization()
    }

    /// Whether browsers reach the server over TLS, where a cookie can be marked `Secure`.
    pub fn is_https(&self) -> bool {
        self.0.scheme() == "https"
    }

    /// Upstream's `isValidRedirectUrl`: the URL parses and its host is this server's or
    /// `localhost`, where a desktop client listens. Scheme, port and path are not compared.
    pub fn is_valid_return_url(&self, return_url: &str) -> bool {
        if return_url.len() > MAX_RETURN_URL_BYTES {
            return false;
        }
        let Ok(url) = Url::parse(return_url) else {
            return false;
        };
        let host = url.host_str();
        host.is_some() && (host == self.0.host_str() || host == Some("localhost"))
    }
}
