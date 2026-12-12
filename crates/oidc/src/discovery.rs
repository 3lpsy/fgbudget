use fgbudget_config::is_https_or_loopback;
use serde::Deserialize;
use url::Url;

use crate::OidcError;

const WELL_KNOWN: &str = "/.well-known/";
const DISCOVERY_PATH: &str = ".well-known/openid-configuration";
const BASIC: &str = "client_secret_basic";
const POST: &str = "client_secret_post";

/// The discovery document's keys this client reads.
#[derive(Deserialize)]
struct Document {
    issuer: Option<String>,
    introspection_endpoint: Option<String>,
    #[serde(default)]
    code_challenge_methods_supported: Vec<String>,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
}

/// What discovery says of the provider.
#[derive(Debug, Clone)]
pub(crate) struct Provider {
    pub issuer: Option<String>,
    pub introspection_endpoint: Option<String>,
    pub supports_s256: bool,
    pub authorization_endpoint: Url,
    pub token_endpoint: Url,
    pub userinfo_endpoint: Url,
    /// The client authenticates in the token request's body, not with a Basic header.
    pub is_post_auth: bool,
}

/// Where the discovery document is: the configured URL when it already names one, else the
/// issuer with the well-known path appended, as upstream's client library resolves it.
pub(crate) fn discovery_url(issuer: &str) -> String {
    if issuer.contains(WELL_KNOWN) {
        issuer.to_owned()
    } else {
        format!("{}/{DISCOVERY_PATH}", issuer.trim_end_matches('/'))
    }
}

impl Provider {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, OidcError> {
        let document: Document = serde_json::from_slice(bytes).map_err(|_| OidcError::Decode)?;
        // Basic is the default, as in upstream; the body only for a provider that rules Basic out.
        let methods = document.token_endpoint_auth_methods_supported;
        let is_post_auth = methods.is_some_and(|methods| {
            !methods.iter().any(|method| method == BASIC)
                && methods.iter().any(|method| method == POST)
        });
        Ok(Self {
            issuer: document.issuer,
            introspection_endpoint: document.introspection_endpoint,
            supports_s256: document
                .code_challenge_methods_supported
                .iter()
                .any(|method| method == "S256"),
            authorization_endpoint: endpoint(&document.authorization_endpoint)?,
            token_endpoint: endpoint(&document.token_endpoint)?,
            userinfo_endpoint: endpoint(&document.userinfo_endpoint)?,
            is_post_auth,
        })
    }
}

/// An endpoint the secret, the code or the access token is sent to: never over plain HTTP
/// off this host.
fn endpoint(value: &str) -> Result<Url, OidcError> {
    let url = Url::parse(value).map_err(|_| OidcError::Decode)?;
    if is_https_or_loopback(&url) {
        Ok(url)
    } else {
        Err(OidcError::InsecureEndpoint)
    }
}
