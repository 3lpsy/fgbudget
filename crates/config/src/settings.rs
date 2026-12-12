use std::net::SocketAddr;
use std::path::PathBuf;

use chrono_tz::Tz;

use crate::{
    ActivityLog, Api, AssistantConfig, Auth, Bridge, Http, Locale, Log, Mcp, Notices, OpenId,
    Proposals, Recurring, Rum, Storage, TracingSettings, Views,
};

/// The resolved, validated settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The Actual protocol, the API and the web UI, plain HTTP for a TLS front.
    pub listen: SocketAddr,
    /// Holds `server.db` and `budgets/`.
    pub data_dir: PathBuf,
    /// The Actual release `GET /info` advertises. Clients compare it to the release they
    /// track, so it is not fgbudget's own version.
    pub actual_version: String,
    /// Serve the web UI from this directory instead of the embedded bundle.
    pub ui_dir: Option<PathBuf>,
    /// The origin clients reach the server at. The OpenID redirect URI is built from it, and a
    /// sign-in may only return to its host.
    pub public_url: Option<String>,
    /// The header a front on loopback names the client in, for the sign-in rate limit.
    pub client_address_header: Option<String>,
    /// A development server: `dev-key` may mint a key without anyone signing in. Only the
    /// config file sets it, and only for a listener on loopback.
    pub dev_mode: bool,
    /// The budget file fgbudget's own API addresses when a request names none.
    pub default_budget: Option<String>,
    /// The zone "today" is taken in when the server dates a change it makes.
    pub timezone: Tz,
    /// A directory of `*.toml` files, one declared budget each, reconciled at start.
    pub declared_dir: Option<PathBuf>,
    /// The amounts of the declared budgets, kept apart because they are private.
    pub declared_amounts_file: Option<PathBuf>,
    /// The owner, members and users of the declared budgets, kept apart because names are
    /// private.
    pub declared_people_file: Option<PathBuf>,
    pub log: Log,
    pub auth: Auth,
    /// `None`: nobody can sign in.
    pub openid: Option<OpenId>,
    pub notices: Notices,
    /// Page sizes of fgbudget's own API.
    pub api: Api,
    /// Compression, timeouts and body limits of the listener.
    pub http: Http,
    /// How the SQLite files are opened and how many budgets stay open.
    pub storage: Storage,
    /// Trace export; off unless `telemetry.tracing.enabled`.
    pub tracing: TracingSettings,
    /// Browser monitoring of the web UI. `None`: the UI is told nothing and loads nothing.
    pub rum: Option<Rum>,
    /// How money and dates read when a budget does not say.
    pub locale: Locale,
    /// How far the budget and the reports of fgbudget's own API reach.
    pub views: Views,
    /// Bank sync, the inbox, received mail and their worker.
    pub bridge: Bridge,
    /// Changes that wait for a person's approval; off unless `proposals.enabled`.
    pub proposals: Proposals,
    /// How long the record of what features did to a budget is kept.
    pub activity_log: ActivityLog,
    /// Subscriptions and bills over the budget's schedules; off unless `recurring.enabled`.
    pub recurring: Recurring,
    /// Retired settings that are set, by file key (`receipts.enabled`): they do nothing, and
    /// the server says so once at start.
    pub retired: Vec<String>,
    /// The chat that reads a budget and proposes changes. `None`: off.
    pub assistant: Option<AssistantConfig>,
    /// The endpoint MCP clients read a budget through; off unless `mcp.enabled`.
    pub mcp: Mcp,
}

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ConfigError {
    message: String,
    key: Option<&'static str>,
}

impl ConfigError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            key: None,
        }
    }

    /// An error one setting's value caused, so whoever shows it can point at that setting.
    pub(crate) fn about(key: &str, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            key: crate::known::variable(key),
        }
    }

    /// The variable of the setting at fault, when one value is.
    pub fn key(&self) -> Option<&'static str> {
        self.key
    }
}
