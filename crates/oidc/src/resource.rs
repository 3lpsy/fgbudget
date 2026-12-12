use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde_json::{Map, Value};
use url::{Url, form_urlencoded::Serializer};

use crate::http::answer;
use crate::{OidcClient, OidcError, UserInfo};

const READ: &str = "fgbudget.read";
const PROPOSE: &str = "fgbudget.propose";
const PROJECT_ROLES: &str = "urn:zitadel:iam:org:projects:roles";

pub struct ResourceGrant {
    pub identity: String,
    pub subject: String,
    pub expires_at: u64,
    pub may_write: bool,
    pub may_propose: bool,
}

/// Scopes requested by pre-registered clients, including the claims used by ordinary login.
pub fn resource_scopes(project: Option<&str>, proposals: bool) -> Vec<String> {
    let mut scopes = vec!["openid".into(), "profile".into(), "email".into()];
    if let Some(id) = project {
        scopes.push(format!("urn:zitadel:iam:org:project:id:{id}:aud"));
        scopes.push(PROJECT_ROLES.into());
    }
    for name in [READ, PROPOSE]
        .into_iter()
        .take(if proposals { 2 } else { 1 })
    {
        scopes.push(match project {
            Some(_) => format!("urn:zitadel:iam:org:project:role:{name}"),
            None => name.to_owned(),
        });
    }
    scopes
}

impl OidcClient {
    /// The delegated client sends its code and secret only to the configured issuer's origin.
    pub async fn ensure_consent_provider(&self) -> Result<(), OidcError> {
        let issuer = self.resource_issuer().ok_or(OidcError::IssuerMismatch)?;
        let provider = self.provider().await?;
        let authority = Url::parse(issuer).map_err(|_| OidcError::IssuerMismatch)?;
        if provider.issuer.as_deref() != Some(issuer) || !provider.supports_s256 {
            return Err(OidcError::IssuerMismatch);
        }
        for endpoint in [&provider.authorization_endpoint, &provider.token_endpoint] {
            if endpoint.origin() != authority.origin()
                || !endpoint.username().is_empty()
                || endpoint.password().is_some()
                || endpoint.fragment().is_some()
            {
                return Err(OidcError::InsecureEndpoint);
            }
        }
        Ok(())
    }

    /// The issuer verifies the token, including its signature and revocation status, on every call.
    pub async fn inspect_resource(
        &self,
        token: &str,
        resource: &str,
        project: Option<&str>,
    ) -> Result<ResourceGrant, OidcError> {
        let issuer = self.resource_issuer().ok_or(OidcError::IssuerMismatch)?;
        let provider = self.provider().await?;
        let authority = Url::parse(issuer).map_err(|_| OidcError::IssuerMismatch)?;
        if provider.issuer.as_deref() != Some(issuer) || !provider.supports_s256 {
            return Err(OidcError::IssuerMismatch);
        }
        let endpoint = provider
            .introspection_endpoint
            .as_deref()
            .and_then(|s| Url::parse(s).ok())
            .ok_or(OidcError::Decode)?;
        for url in [&endpoint, &provider.userinfo_endpoint] {
            if url.origin() != authority.origin()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
            {
                return Err(OidcError::InsecureEndpoint);
            }
        }
        let body = Serializer::new(String::new())
            .append_pair("token", token)
            .append_pair("token_type_hint", "access_token")
            .finish();
        let basic = self.resource_auth.as_ref().ok_or(OidcError::Decode)?;
        let request = self
            .http
            .post(endpoint)
            .header(AUTHORIZATION, basic)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(ACCEPT, "application/json")
            .body(body);
        let bytes = answer(request).await?;
        let claims =
            serde_json::from_slice::<Map<String, Value>>(&bytes).map_err(|_| OidcError::Decode)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| OidcError::Decode)?
            .as_secs();
        let sub = validate(&claims, issuer, project.unwrap_or(resource), now)?;
        let (may_propose, may_write) = permissions(&claims, project)?;
        // Login uses UserInfo's identity claim order. Require the same subject from both endpoints.
        let mut bearer =
            HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| OidcError::NotBearer)?;
        bearer.set_sensitive(true);
        let req = self
            .http
            .get(provider.userinfo_endpoint.clone())
            .header(AUTHORIZATION, bearer)
            .header(ACCEPT, "application/json");
        let bytes = answer(req).await?;
        let user =
            serde_json::from_slice::<Map<String, Value>>(&bytes).map_err(|_| OidcError::Decode)?;
        if user.get("sub").and_then(Value::as_str) != Some(sub) {
            return Err(OidcError::NotBearer);
        }
        Ok(ResourceGrant {
            identity: UserInfo::from_claims(&user)?.identity,
            subject: sub.to_owned(),
            expires_at: claims
                .get("exp")
                .and_then(Value::as_u64)
                .ok_or(OidcError::NotBearer)?,
            may_write,
            may_propose,
        })
    }
}

fn validate<'a>(
    claims: &'a Map<String, Value>,
    issuer: &str,
    audience: &str,
    now: u64,
) -> Result<&'a str, OidcError> {
    let audience_matches = match claims.get("aud") {
        Some(Value::String(aud)) => aud == audience,
        Some(Value::Array(aud)) => {
            aud.iter().all(Value::is_string) && aud.iter().any(|a| a.as_str() == Some(audience))
        }
        _ => false,
    };
    if claims.get("active").and_then(Value::as_bool) != Some(true)
        || claims.get("iss").and_then(Value::as_str) != Some(issuer)
        || !audience_matches
        || claims
            .get("exp")
            .and_then(Value::as_u64)
            .is_none_or(|exp| exp <= now)
        || claims
            .get("nbf")
            .is_some_and(|v| v.as_u64().is_none_or(|nbf| nbf > now))
        || claims
            .get("token_type")
            .and_then(Value::as_str)
            .is_none_or(|s| !s.eq_ignore_ascii_case("bearer"))
    {
        return Err(OidcError::NotBearer);
    }
    claims
        .get("sub")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.len() <= 255 && !s.chars().any(char::is_control))
        .ok_or(OidcError::NotBearer)
}

fn permissions(
    claims: &Map<String, Value>,
    project: Option<&str>,
) -> Result<(bool, bool), OidcError> {
    let granted = claims
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let has = |scope: &str| granted.split_ascii_whitespace().any(|s| s == scope);
    if !resource_scopes(project, false).iter().all(|s| has(s)) {
        return Err(OidcError::InsufficientScope);
    }
    if let Some(id) = project {
        let roles = claims.get(&format!("urn:zitadel:iam:org:project:{id}:roles"));
        let has_role = |name: &str| {
            let contains = |roles: &Value| {
                roles
                    .get(name)
                    .and_then(Value::as_object)
                    .is_some_and(|orgs| {
                        orgs.values()
                            .any(|domain| domain.as_str().is_some_and(|s| !s.is_empty()))
                    })
            };
            roles.is_some_and(|v| {
                contains(v) || v.as_array().is_some_and(|arr| arr.iter().any(contains))
            })
        };
        if !has_role(READ) {
            return Err(OidcError::InsufficientScope);
        }
        Ok((
            has("urn:zitadel:iam:org:project:role:fgbudget.propose") && has_role(PROPOSE),
            has("urn:zitadel:iam:org:project:role:fgbudget.write") && has_role("fgbudget.write"),
        ))
    } else {
        Ok((has(PROPOSE), has("fgbudget.write")))
    }
}
