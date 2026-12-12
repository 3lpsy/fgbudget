// Each test file uses its own part of these helpers.
#![allow(dead_code)]

pub mod api;
pub mod assistant;
pub mod bridge;
pub mod budget;
pub mod large;
pub mod limits;
pub mod mail;
pub mod mcp;
pub mod measure;
pub mod pages;
pub mod perf_assistant;
pub mod perf_mcp;
pub mod perf_recurring;
pub mod proposals;
pub mod provider;
pub mod recurring;
pub mod reference;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::header::{CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use chrono::Utc;
use fgbudget_auth::PublicUrl;
use fgbudget_config::{TokenExpiration, UserCreationMode};
use fgbudget_handlers::{AppState, OpenIdSignIn, SignInSettings};
use fgbudget_handlers_proposals::Filing;
use fgbudget_oidc::{OidcClient, OidcSettings};
use fgbudget_orm::{DbConnection, file};
use sea_orm::{ActiveModelTrait, ActiveValue::Set};
use serde_json::{Value, json};
use tower::ServiceExt;
use url::Url;

use provider::{CLIENT_ID, CLIENT_SECRET, FakeProvider, REDIRECT_URI};

pub const PUBLIC_URL: &str = "https://budget.example.test";

pub const TEST_SERVER_VERSION: &str = "9.8.7";

/// What a request was answered with.
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

/// What a request was answered with, when the body may not be text.
pub struct RawReply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl RawReply {
    pub fn text(&self) -> String {
        String::from_utf8(self.body.clone()).unwrap()
    }

    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

/// The real router on a temporary data directory, with a provider to sign in at.
pub struct TestApp {
    pub db: DbConnection,
    pub provider: FakeProvider,
    pub state: AppState,
    router: Router,
    data: tempfile::TempDir,
    mode: UserCreationMode,
    expiration: TokenExpiration,
}

impl TestApp {
    pub async fn new() -> Self {
        Self::with(UserCreationMode::Manual, TokenExpiration::Never).await
    }

    pub async fn with(mode: UserCreationMode, expiration: TokenExpiration) -> Self {
        let data = tempfile::tempdir().unwrap();
        let db = fgbudget_migrations::connect(&data.path().join("server.db"))
            .await
            .unwrap();
        let provider = FakeProvider::start().await;
        let state = state(&db, data.path(), &provider, mode, expiration);
        Self {
            router: router(&state),
            db,
            provider,
            state,
            data,
            mode,
            expiration,
        }
    }

    /// Where the server keeps `server.db` and `budgets/`.
    pub fn data_dir(&self) -> &Path {
        self.data.path()
    }

    /// The server as a new process finds its data directory: nothing open, nothing remembered.
    pub fn restart(&mut self) {
        let (mode, expiration) = (self.mode, self.expiration);
        self.state = state(&self.db, self.data.path(), &self.provider, mode, expiration);
        self.router = router(&self.state);
    }

    /// The same server with another default budget or zone for its own API.
    pub fn set_scope(&mut self, scope: fgbudget_extractors::ScopeSettings) {
        self.state = self.state.clone().with_scope(scope);
        self.router = router(&self.state);
    }

    /// The same server showing this of itself: its log buffer, job state and monitoring.
    pub fn set_observe(&mut self, observe: fgbudget_handlers::Observe) {
        self.state = self.state.clone().with_observe(observe);
        self.router = router(&self.state);
    }

    /// The same server with bank sync, an inbox and received mail to answer from.
    pub fn set_bridge(&mut self, worker: std::sync::Arc<fgbudget_worker::Worker>) {
        let control = std::sync::Arc::new(fgbudget_worker::Control::new(worker));
        self.state = self.state.clone().with_bridge(control);
        self.router = router(&self.state);
    }

    /// The same server with these page sizes in place of the defaults.
    pub fn set_pages(&mut self, default_size: u32, max_size: u32) {
        let pages = fgbudget_handlers::PageLimits {
            default_size,
            max_size,
        };
        self.state = self.state.clone().with_pages(pages);
        self.router = router(&self.state);
    }

    /// The same server taking at most this many rows in one bulk request.
    pub fn set_bulk_max_items(&mut self, max_items: u32) {
        self.state = self.state.clone().with_bulk_max_items(max_items);
        self.router = router(&self.state);
    }

    pub fn set_config(&mut self, config: fgbudget_config::SavedConfig) {
        self.state.config = Some(std::sync::Arc::new(config));
        self.router = router(&self.state);
    }

    /// The same server with these proposal settings in place of the default, which is off.
    /// The stored proposals stay: they live in the database.
    pub fn set_proposals(&mut self, settings: fgbudget_handlers::ProposalSettings) {
        self.state = self.state.clone().with_proposals(settings);
        self.router = router(&self.state);
    }

    /// The same server with these recurring settings in place of the default, which is off.
    pub fn set_recurring(&mut self, settings: fgbudget_handlers::RecurringSettings) {
        self.state = self.state.clone().with_recurring(settings);
        self.router = router(&self.state);
    }

    /// The same server reached at another public URL, or with none set: what names the
    /// session cookie and the origin its requests must come from.
    pub fn set_public_url(&mut self, public_url: Option<&str>) {
        let public_url = public_url.map(|url| PublicUrl::parse(url).unwrap());
        let cookie = fgbudget_extractors::SessionCookie::new(public_url.as_ref());
        self.state = self.state.clone().with_session_cookie(cookie);
        self.router = router(&self.state);
    }

    /// The same server as a development one, or not.
    pub fn set_dev_mode(&mut self, dev_mode: bool) {
        self.state = self.state.clone().with_dev_mode(dev_mode);
        self.router = router(&self.state);
    }

    pub async fn send_raw(&self, request: Request<Body>) -> RawReply {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        RawReply {
            status: parts.status,
            headers: parts.headers,
            body: bytes.to_vec(),
        }
    }

    pub async fn send(&self, request: Request<Body>) -> Reply {
        let raw = self.send_raw(request).await;
        Reply {
            status: raw.status,
            body: raw.text(),
            headers: raw.headers,
        }
    }

    /// A GET with the token where Actual clients put it for one.
    pub async fn get(&self, path: &str, token: Option<&str>) -> Reply {
        let mut request = Request::get(path);
        if let Some(token) = token {
            request = request.header("x-actual-token", token);
        }
        self.send(request.body(Body::empty()).unwrap()).await
    }

    /// A JSON request with the token in the `x-actual-token` header.
    pub async fn json(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Value,
    ) -> Reply {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            request = request.header("x-actual-token", token);
        }
        self.send(request.body(Body::from(body.to_string())).unwrap())
            .await
    }

    pub async fn post(&self, path: &str, token: Option<&str>, body: Value) -> Reply {
        self.json(Method::POST, path, token, body).await
    }

    /// Starts a sign-in as a client does and returns the provider URL it is sent to.
    pub async fn begin_login(&self) -> Url {
        let body = json!({"loginMethod": "openid", "returnUrl": PUBLIC_URL});
        let reply = self.post("/account/login", None, body).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        Url::parse(reply.json()["data"]["returnUrl"].as_str().unwrap()).unwrap()
    }

    /// The browser's part: signs in at the provider with these claims and follows it back to
    /// the server's callback.
    pub async fn finish_login(&self, authorization: &Url, claims: Value) -> Reply {
        let parameter = |name: &str| {
            let mut pairs = authorization.query_pairs();
            pairs.find(|(key, _)| key == name).unwrap().1.into_owned()
        };
        let code = self.provider.sign_in(&parameter("code_challenge"), claims);
        let state = parameter("state");
        let callback = format!("/openid/callback?code={code}&state={state}");
        self.get(&callback, None).await
    }

    /// The whole flow; the session token the client picks up from the last redirect.
    pub async fn sign_in(&self, claims: Value) -> String {
        let authorization = self.begin_login().await;
        let reply = self.finish_login(&authorization, claims).await;
        assert_eq!(reply.status, StatusCode::FOUND, "{}", reply.body);
        let location = reply.headers[LOCATION].to_str().unwrap();
        let prefix = format!("{PUBLIC_URL}/openid-cb?token=");
        location.strip_prefix(&prefix).unwrap().to_owned()
    }

    /// The id of the user a token signs in, as `validate` reports it.
    pub async fn user_id(&self, token: &str) -> String {
        let reply = self.get("/account/validate", Some(token)).await;
        reply.json()["data"]["userId"].as_str().unwrap().to_owned()
    }

    /// A budget file owned by a user, as an upload would have stored it.
    pub async fn file(&self, id: &str, owner_id: &str) {
        let now = Utc::now();
        let row = file::ActiveModel {
            id: Set(id.to_owned()),
            group_id: Set(Some(format!("group-{id}"))),
            sync_version: Set(Some(2)),
            encrypt_meta: Set(None),
            name: Set("Household".to_owned()),
            owner_id: Set(owner_id.to_owned()),
            deleted: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
        };
        row.insert(&self.db).await.unwrap();
    }
}

fn state(
    db: &DbConnection,
    data_dir: &Path,
    provider: &FakeProvider,
    mode: UserCreationMode,
    expiration: TokenExpiration,
) -> AppState {
    let client = OidcClient::new(OidcSettings {
        issuer: &provider.issuer,
        client_id: CLIENT_ID,
        client_secret: CLIENT_SECRET,
        redirect_uri: REDIRECT_URI,
        ca_file: None,
        timeouts: fgbudget_oidc::Timeouts::default(),
    });
    let settings = SignInSettings {
        token_expiration: expiration,
        user_creation_mode: mode,
        client_address_header: None,
        openid: Some(OpenIdSignIn {
            public_url: PublicUrl::parse(PUBLIC_URL).unwrap(),
            client: client
                .unwrap()
                .with_introspection("resource", "resource-secret")
                .unwrap(),
        }),
        ..SignInSettings::default()
    };
    AppState::new(
        TEST_SERVER_VERSION,
        "26.10.0",
        db.clone(),
        data_dir,
        settings,
        Arc::new(Filing),
    )
}

fn router(state: &AppState) -> Router {
    let peer = SocketAddr::from(([192, 0, 2, 10], 40000));
    fgbudget_router::router(state.clone()).layer(MockConnectInfo(peer))
}

/// Three people signed in: ada, the server's owner and an admin, then bo and cy, `BASIC` users
/// she made. Their session tokens, in that order.
pub async fn three_users(app: &TestApp) -> (String, String, String) {
    let ada_token = app.sign_in(ada()).await;
    let mut tokens = Vec::new();
    for (name, display, sub) in [("bo", "Bo", "77aa"), ("cy", "Cy", "88bb")] {
        let new =
            json!({"userName": name, "displayName": display, "role": "BASIC", "enabled": true});
        let created = app.post("/admin/users", Some(&ada_token), new).await;
        assert_eq!(created.status, StatusCode::OK, "{}", created.body);
        let claims = json!({"sub": sub, "preferred_username": name});
        tokens.push(app.sign_in(claims).await);
    }
    let cy = tokens.pop().unwrap();
    (ada_token, tokens.pop().unwrap(), cy)
}

/// The claims of the first person to sign in: the owner.
pub fn ada() -> Value {
    json!({"sub": "f3b1", "preferred_username": "ada", "name": "Ada Example"})
}
