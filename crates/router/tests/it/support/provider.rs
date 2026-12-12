use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

pub const CLIENT_ID: &str = "fgbudget";
pub const CLIENT_SECRET: &str = "provider-test-secret";
pub const CONSENT_CLIENT: &str = "consent-upstream";
pub const CONSENT_SECRET: &str = "fixture-consent-secret";
pub const CONSENT_REDIRECT: &str = "https://budget.example.test/mcp/oauth/upstream";
pub const REDIRECT_URI: &str = "https://budget.example.test/openid/callback";

/// What the provider remembers of a sign-in between the browser's visit and the code's
/// redemption.
#[derive(Clone)]
struct Issued {
    resource: Option<Value>,
    challenge: String,
    claims: Value,
}

#[derive(Default)]
struct Ledger {
    codes: HashMap<String, Issued>,
    refresh: HashMap<String, Issued>,
    tokens: HashMap<String, Value>,
    issued: u32,
    introspections: HashMap<String, Value>,
    resource_checks: usize,
    disable_pkce: bool,
}

/// A small OpenID provider in this process: discovery, token and UserInfo over real HTTP on
/// loopback. The browser's visit to the sign-in page is `sign_in`.
#[derive(Clone)]
pub struct FakeProvider {
    pub issuer: String,
    ledger: Arc<Mutex<Ledger>>,
}

impl FakeProvider {
    pub async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .unwrap();
        let provider = Self {
            issuer: format!("http://{}", listener.local_addr().unwrap()),
            ledger: Arc::default(),
        };
        let app = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/token", post(token))
            .route("/introspect", post(introspect))
            .route("/userinfo", get(userinfo))
            .with_state(provider.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        provider
    }

    pub fn set_resource_token(&self, token: &str, claims: Value, userinfo: Value) {
        let mut ledger = self.ledger.lock().unwrap();
        ledger.introspections.insert(token.into(), claims);
        ledger.tokens.insert(token.into(), userinfo);
    }
    pub fn disable_pkce(&self) {
        self.ledger.lock().unwrap().disable_pkce = true;
    }
    pub fn resource_checks(&self) -> usize {
        self.ledger.lock().unwrap().resource_checks
    }

    /// What the provider's sign-in page does once the user is in: a code for these claims, tied
    /// to the challenge the authorization URL carried.
    pub fn sign_in(&self, challenge: &str, claims: Value) -> String {
        self.issue(challenge, claims, None)
    }

    pub fn sign_in_consent(&self, challenge: &str, claims: Value, resource: Value) -> String {
        self.issue(challenge, claims, Some(resource))
    }

    fn issue(&self, challenge: &str, claims: Value, resource: Option<Value>) -> String {
        let mut ledger = self.ledger.lock().unwrap();
        ledger.issued += 1;
        let code = format!("code-{}", ledger.issued);
        let issued = Issued {
            resource,
            challenge: challenge.to_owned(),
            claims,
        };
        ledger.codes.insert(code.clone(), issued);
        code
    }
}

async fn discovery(State(provider): State<FakeProvider>) -> Json<Value> {
    let issuer = &provider.issuer;
    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "introspection_endpoint": format!("{issuer}/introspect"),
        "code_challenge_methods_supported": if provider.ledger.lock().unwrap().disable_pkce { vec![] } else { vec!["S256"] },
        "userinfo_endpoint": format!("{issuer}/userinfo"),
    }))
}

fn refused(error: &str) -> (StatusCode, Json<Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": error })))
}

/// Redeems a code once, for the right client, redirect URI and PKCE verifier only.
async fn token(
    State(provider): State<FakeProvider>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let field = |name: &str| form.get(name).map(String::as_str).unwrap_or_default();
    let mut ledger = provider.ledger.lock().unwrap();
    let refresh = field("grant_type") == "refresh_token";
    let issued = if refresh {
        ledger.refresh.remove(field("refresh_token"))
    } else {
        ledger.codes.remove(field("code"))
    }
    .ok_or_else(|| refused("invalid_grant"))?;
    let (id, secret, redirect) = if issued.resource.is_some() {
        (CONSENT_CLIENT, CONSENT_SECRET, CONSENT_REDIRECT)
    } else {
        (CLIENT_ID, CLIENT_SECRET, REDIRECT_URI)
    };
    let expected = format!("Basic {}", STANDARD.encode(format!("{id}:{secret}")));
    if headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some(expected.as_str()) {
        return Err(refused("invalid_client"));
    }
    if !refresh
        && (field("grant_type") != "authorization_code"
            || field("redirect_uri") != redirect
            || fgbudget_oidc::challenge(field("code_verifier")) != issued.challenge)
    {
        return Err(refused("invalid_grant"));
    }
    ledger.issued += 1;
    let access = format!("access-{}", ledger.issued);
    let mut answer =
        json!({"access_token":access,"token_type":"Bearer","expires_in":3600,"id_token":"unused"});
    ledger.tokens.insert(access.clone(), issued.claims.clone());
    if let Some(resource) = &issued.resource {
        ledger.introspections.insert(access, resource.clone());
        let token = format!("refresh-{}", ledger.issued);
        ledger.refresh.insert(token.clone(), issued);
        answer["refresh_token"] = json!(token);
    }
    Ok(Json(answer))
}

async fn introspect(
    State(provider): State<FakeProvider>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    let auth = format!("Basic {}", STANDARD.encode("resource:resource-secret"));
    if headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some(auth.as_str()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut ledger = provider.ledger.lock().unwrap();
    ledger.resource_checks += 1;
    let claims = form
        .get("token")
        .and_then(|token| ledger.introspections.get(token));
    Ok(Json(
        claims.cloned().unwrap_or_else(|| json!({"active":false})),
    ))
}

async fn userinfo(
    State(provider): State<FakeProvider>,
    headers: HeaderMap,
) -> Result<Json<Value>, StatusCode> {
    let bearer = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok());
    let token = bearer.and_then(|value| value.strip_prefix("Bearer "));
    let ledger = provider.ledger.lock().unwrap();
    let claims = token.and_then(|token| ledger.tokens.get(token));
    claims.cloned().map(Json).ok_or(StatusCode::UNAUTHORIZED)
}
