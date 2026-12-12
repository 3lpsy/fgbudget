use fgbudget_config::McpConsent;
use fgbudget_oidc::challenge;
use serde::Deserialize;
use url::Url;

pub const READ: &str = "fgbudget.read";
pub const WRITE: &str = "fgbudget.write";
pub const CLIENT_NAME: &str = "Budget MCP CLI";

#[derive(Clone, Deserialize)]
pub struct Authorization {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub resource: String,
    pub state: String,
    pub code_challenge: String,
    pub code_challenge_method: String,
    #[serde(default)]
    pub scope: String,
}

impl Authorization {
    pub fn is_valid(&self, consent: &McpConsent, resource: &str, writes: bool) -> bool {
        let scopes = self.scope.split_ascii_whitespace().collect::<Vec<_>>();
        self.resource == resource
            && self.response_type == "code"
            && self.code_challenge_method == "S256"
            && self.code_challenge.len() == 43
            && self
                .code_challenge
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            && !self.state.is_empty()
            && self.state.len() <= 1024
            && self.state.bytes().all(|b| b.is_ascii_graphic())
            && self.scope.len() <= 256
            && (scopes.is_empty() || scopes.contains(&READ))
            && scopes
                .iter()
                .all(|s| *s == READ || *s == "offline_access" || (writes && *s == WRITE))
            && is_registered_redirect(consent, &self.client_id, &self.redirect_uri, resource)
    }

    pub fn is_write_asked(&self) -> bool {
        self.scope.split_ascii_whitespace().any(|s| s == WRITE)
    }
    pub fn is_refresh_asked(&self) -> bool {
        self.scope
            .split_ascii_whitespace()
            .any(|s| s == "offline_access")
    }

    pub fn redirect(&self, issuer: &str, key: &str, value: &str) -> Option<Url> {
        let mut url = Url::parse(&self.redirect_uri).ok()?;
        url.query_pairs_mut()
            .append_pair(key, value)
            .append_pair("state", &self.state)
            .append_pair("iss", issuer);
        Some(url)
    }
}

pub fn is_registered_redirect(
    consent: &McpConsent,
    client: &str,
    uri: &str,
    resource: &str,
) -> bool {
    if client != consent.cli_id {
        return consent
            .https_clients
            .get(client)
            .is_some_and(|callback| uri == callback);
    }
    let callback = "http://127.0.0.1:19876/callback";
    uri == callback
        || uri == "http://localhost:19876/callback"
        || uri == format!("{callback}/{}", &challenge(resource)[..12])
}

pub fn is_valid_verifier(verifier: &str, expected: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
        && challenge(verifier) == expected
}

pub fn granted_scope(write: bool, offline: bool) -> String {
    let mut scope = READ.to_owned();
    if write {
        scope.push(' ');
        scope.push_str(WRITE);
    }
    if offline {
        scope.push_str(" offline_access");
    }
    scope
}

pub fn is_grant_days(days: u16) -> bool {
    matches!(days, 1 | 7 | 30 | 90)
}
