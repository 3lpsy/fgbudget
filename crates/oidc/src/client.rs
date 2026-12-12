use std::fmt;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use fgbudget_tls_trust::CaFile;
use fgbudget_trace_context::{Operation, operation_result};
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::OnceCell;
use url::form_urlencoded::{Serializer, byte_serialize};

use crate::discovery::{Provider, discovery_url};
use crate::http::{Timeouts, answer, client};
use crate::{OidcError, UserInfo, challenge};

/// What upstream asks the provider for.
const SCOPE: &str = "openid email profile";
const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";
const CA_SETTING: &str = "openid.ca_file";

/// What the client is built from. `redirect_uri` is the server's own callback.
#[derive(Clone, Copy)]
pub struct OidcSettings<'a> {
    pub issuer: &'a str,
    pub client_id: &'a str,
    pub client_secret: &'a str,
    pub redirect_uri: &'a str,
    pub ca_file: Option<&'a Path>,
    /// How long connecting and one request may take.
    pub timeouts: Timeouts,
}

/// What the provider grants for a code. Not `Debug`: the access token is a credential.
#[derive(Serialize, Deserialize)]
pub struct Grant {
    pub refresh_token: Option<String>,
    pub access_token: String,
    /// Seconds the access token lasts, when the provider says.
    pub expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    refresh_token: Option<String>,
    access_token: String,
    token_type: Option<String>,
    expires_in: Option<u64>,
}

/// The server as a confidential client of one OpenID provider.
pub struct OidcClient {
    pub(crate) http: reqwest::Client,
    pub(crate) resource_auth: Option<HeaderValue>,
    discovery_url: String,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    /// Discovered at the first sign-in and kept: a provider that was down at startup is asked
    /// again by the next attempt.
    provider: OnceCell<Provider>,
}

// The secret must not reach a log through a derived `Debug`.
impl fmt::Debug for OidcClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OidcClient")
            .field("redirect_uri", &self.redirect_uri)
            .finish_non_exhaustive()
    }
}

impl OidcClient {
    /// Builds the client and reads the CA file, so a bad one is found at startup. The provider
    /// itself is not contacted here.
    pub fn new(settings: OidcSettings) -> Result<Self, OidcError> {
        let ca = settings.ca_file.map(|path| CaFile {
            setting: CA_SETTING,
            path,
        });
        Ok(Self {
            http: client(
                settings.issuer.starts_with("https://"),
                ca,
                settings.timeouts,
            )?,
            resource_auth: None,
            discovery_url: discovery_url(settings.issuer),
            client_id: settings.client_id.to_owned(),
            client_secret: settings.client_secret.to_owned(),
            redirect_uri: settings.redirect_uri.to_owned(),
            provider: OnceCell::new(),
        })
    }

    pub fn with_introspection(mut self, id: &str, secret: &str) -> Result<Self, OidcError> {
        self.resource_auth = Some(basic(id, secret)?);
        Ok(self)
    }

    pub fn resource_issuer(&self) -> Option<&str> {
        self.resource_auth.as_ref()?;
        self.discovery_url
            .strip_suffix("/.well-known/openid-configuration")
    }

    pub(crate) async fn provider(&self) -> Result<&Provider, OidcError> {
        let discover = || async {
            let request = self.http.get(&self.discovery_url).header(ACCEPT, JSON);
            Provider::parse(&operation_result(Operation::OidcDiscovery, answer(request)).await?)
        };
        self.provider.get_or_try_init(discover).await
    }

    /// Where the browser is sent to sign in. `state` ties the answer to the attempt, and the
    /// challenge ties the code to the verifier the server kept.
    pub async fn authorization_url(
        &self,
        state: &str,
        verifier: &str,
    ) -> Result<String, OidcError> {
        self.scoped_authorization_url(state, verifier, SCOPE, None)
            .await
    }

    pub async fn scoped_authorization_url(
        &self,
        state: &str,
        verifier: &str,
        scope: &str,
        resource: Option<&str>,
    ) -> Result<String, OidcError> {
        let mut url = self.provider().await?.authorization_endpoint.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("scope", scope)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("state", state)
            .append_pair("code_challenge", &challenge(verifier))
            .append_pair("code_challenge_method", "S256");
        if let Some(resource) = resource {
            url.query_pairs_mut().append_pair("resource", resource);
        }
        Ok(url.into())
    }

    /// Redeems the code the provider sent back, with the verifier of its challenge. `issuer` is
    /// the callback's `iss` parameter: a provider that sends one must be the configured one.
    pub async fn redeem(
        &self,
        code: &str,
        verifier: &str,
        issuer: Option<&str>,
    ) -> Result<Grant, OidcError> {
        let provider = self.provider().await?;
        if let (Some(sent), Some(known)) = (issuer, provider.issuer.as_deref())
            && sent != known
        {
            return Err(OidcError::IssuerMismatch);
        }
        let form = Serializer::new(String::new())
            .append_pair("grant_type", "authorization_code")
            .append_pair("code", code)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("code_verifier", verifier)
            .finish();
        self.exchange(form, provider).await
    }

    pub async fn refresh(&self, token: &str) -> Result<Grant, OidcError> {
        let form = Serializer::new(String::new())
            .append_pair("grant_type", "refresh_token")
            .append_pair("refresh_token", token)
            .finish();
        self.exchange(form, self.provider().await?).await
    }

    async fn exchange(&self, mut form: String, provider: &Provider) -> Result<Grant, OidcError> {
        let mut request = self
            .http
            .post(provider.token_endpoint.clone())
            .header(CONTENT_TYPE, FORM)
            .header(ACCEPT, JSON);
        if provider.is_post_auth {
            let auth = Serializer::new(String::new())
                .append_pair("client_id", &self.client_id)
                .append_pair("client_secret", &self.client_secret)
                .finish();
            form.push('&');
            form.push_str(&auth);
        } else {
            request = request.header(AUTHORIZATION, basic(&self.client_id, &self.client_secret)?);
        }
        let bytes = operation_result(Operation::OidcToken, answer(request.body(form))).await?;
        let token: TokenAnswer = serde_json::from_slice(&bytes).map_err(|_| OidcError::Decode)?;
        let is_bearer = token
            .token_type
            .is_none_or(|kind| kind.eq_ignore_ascii_case("bearer"));
        if !is_bearer || token.access_token.is_empty() {
            return Err(OidcError::NotBearer);
        }
        Ok(Grant {
            refresh_token: token.refresh_token.filter(|s| !s.is_empty()),
            access_token: token.access_token,
            expires_in: token.expires_in,
        })
    }

    /// Who the access token belongs to, as the provider's UserInfo endpoint says.
    pub async fn user_info(&self, grant: &Grant) -> Result<UserInfo, OidcError> {
        let provider = self.provider().await?;
        let mut bearer = HeaderValue::from_str(&format!("Bearer {}", grant.access_token))
            .map_err(|_| OidcError::NotBearer)?;
        bearer.set_sensitive(true);
        let request = self
            .http
            .get(provider.userinfo_endpoint.clone())
            .header(AUTHORIZATION, bearer)
            .header(ACCEPT, JSON);
        let bytes = operation_result(Operation::OidcUserInfo, answer(request)).await?;
        let claims: Map<String, Value> =
            serde_json::from_slice(&bytes).map_err(|_| OidcError::Decode)?;
        UserInfo::from_claims(&claims)
    }
}

/// `client_secret_basic`: both parts form-encoded before they are joined, as RFC 6749 asks.
fn basic(id: &str, secret: &str) -> Result<HeaderValue, OidcError> {
    let encode = |part: &str| byte_serialize(part.as_bytes()).collect::<String>();
    let credentials = format!("{}:{}", encode(id), encode(secret));
    let mut basic = HeaderValue::from_str(&format!("Basic {}", STANDARD.encode(credentials)))
        .map_err(|_| OidcError::Build("the client cannot be a header".to_owned()))?;
    basic.set_sensitive(true);
    Ok(basic)
}
