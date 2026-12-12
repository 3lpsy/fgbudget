use std::path::Path;
use std::sync::Arc;

use axum::extract::FromRef;
use fgbudget_api_keys::ApiKeys;
use fgbudget_assistant::Assistant;
use fgbudget_auth::{FailureLimiter, Sessions};
use fgbudget_config::{DEFAULT_BULK_MAX_ITEMS, Http};
use fgbudget_extractors::{Authenticator, ScopeSettings, SessionCookie};
use fgbudget_merge::Limits;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_proposals::{ProposalSettings, Proposals};
use fgbudget_recurring_upkeep::Upkeep;
use fgbudget_wire_meta::PageLimits;
use fgbudget_worker_api::WorkerControl;

use super::sign_in::{SignIn, SignInSettings};
use crate::filing::ProposalFiling;
use crate::{McpGate, Observe};

/// What every handler can reach. Cloned per request, so each part is shared, never copied.
#[derive(Clone)]
pub struct AppState {
    pub config: Option<Arc<fgbudget_config::SavedConfig>>,
    pub server_version: &'static str,
    /// The Actual release advertised to clients (`actual_version`).
    pub actual_version: Arc<str>,
    pub db: DbConnection,
    pub authenticator: Arc<Authenticator>,
    /// The web UI's session cookie: its name and attributes, and the origin its requests
    /// come from. Read on fgbudget's own API only.
    pub session_cookie: Arc<SessionCookie>,
    pub sign_in: Arc<SignIn>,
    /// The budget files on disk and the ones open. A file is reached only through its lease.
    pub budgets: Arc<Registry>,
    /// Which budget fgbudget's own API addresses by default, and the zone of its "today".
    pub scope: Arc<ScopeSettings>,
    /// A development server (`dev_mode`), which `GET /api/v1/about` tells the web UI.
    pub dev_mode: bool,
    /// The page sizes every list of fgbudget's own API allows (`[api]`).
    pub pages: Arc<PageLimits>,
    /// The log buffer, the job state and the monitoring settings.
    pub observe: Arc<Observe>,
    /// Bank sync, the inbox and received mail. `None`: a server built without them, where
    /// every optional feature reads as off.
    pub bridge: Option<Arc<dyn WorkerControl>>,
    /// Compression, timeouts and body limits the router and the web UI's files follow.
    pub http: Http,
    /// How far apart two transactions may be and still be offered for merging.
    pub merge: Limits,
    /// The most rows one bulk request may name or match (`bulk.max_items`).
    pub bulk_max_items: u32,
    /// Changes that wait for a person's approval. Off unless `proposals.enabled`.
    pub proposals: Proposals,
    /// How mail and reference jobs file proposals.
    pub filing: Arc<dyn ProposalFiling>,
    /// Subscriptions and bills over the budget's schedules, with the pass the worker shares.
    /// Off unless `recurring.enabled`.
    pub recurring: Arc<Upkeep>,
    /// The chat that reads a budget and proposes changes. `None`: off.
    pub assistant: Option<Arc<Assistant>>,
    /// The MCP endpoint: its settings and calls per key. Off unless `mcp.enabled`.
    pub mcp: Arc<McpGate>,
}

impl AppState {
    /// `data_dir` is where `budgets/` lives, beside the server database. `filing` is
    /// `fgbudget-handlers-proposals`' `Filing`.
    pub fn new(
        server_version: &'static str,
        actual_version: &str,
        db: DbConnection,
        data_dir: &Path,
        settings: SignInSettings,
        filing: Arc<dyn ProposalFiling>,
    ) -> Self {
        let sessions = Sessions::new(db.clone(), settings.token_expiration);
        let mut authenticator = Authenticator::new(sessions.clone(), ApiKeys::new(db.clone()));
        if let Some(header) = settings.client_address_header {
            authenticator = authenticator.with_client_address_header(header);
        }
        // A server that signs people in knows its public URL, which decides the cookie.
        let public_url = settings.openid.as_ref().map(|openid| &openid.public_url);
        Self {
            session_cookie: Arc::new(SessionCookie::new(public_url)),
            config: None,
            server_version,
            actual_version: actual_version.into(),
            budgets: Arc::new(Registry::new(data_dir, db.clone())),
            scope: Arc::default(),
            dev_mode: false,
            pages: Arc::default(),
            observe: Arc::default(),
            bridge: None,
            http: Http::default(),
            merge: Limits::default(),
            bulk_max_items: DEFAULT_BULK_MAX_ITEMS,
            proposals: Proposals::new(db.clone(), ProposalSettings::default()),
            filing,
            recurring: Arc::default(),
            assistant: None,
            mcp: Arc::default(),
            db,
            authenticator: Arc::new(authenticator),
            sign_in: Arc::new(SignIn {
                sessions,
                user_creation_mode: settings.user_creation_mode,
                limiter: settings.limiter,
                starts: FailureLimiter::sign_in_starts(),
                openid: settings.openid,
            }),
        }
    }
}

impl FromRef<AppState> for Arc<Registry> {
    fn from_ref(state: &AppState) -> Self {
        state.budgets.clone()
    }
}

impl FromRef<AppState> for DbConnection {
    fn from_ref(state: &AppState) -> Self {
        state.db.clone()
    }
}

impl FromRef<AppState> for Arc<ScopeSettings> {
    fn from_ref(state: &AppState) -> Self {
        state.scope.clone()
    }
}

impl FromRef<AppState> for Arc<Authenticator> {
    fn from_ref(state: &AppState) -> Self {
        state.authenticator.clone()
    }
}
