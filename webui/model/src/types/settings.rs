use serde::{Deserialize, Serialize};

use super::{Id, Locale, Role, Views};

/// Someone with access to the budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub user_id: Id,
    pub display_name: String,
    pub role: Role,
    pub is_you: bool,
}

/// An API key as a list shows it. The key itself is never part of it. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: i64,
    pub name: String,
    /// The start of the key, to tell keys apart.
    pub prefix: String,
    pub read_only: bool,
    pub created_at: i64,
    pub last_used_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiKeyInput {
    pub name: String,
    pub read_only: bool,
}

/// The answer to a mint: the one time the key itself leaves the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiKeyCreated {
    pub key: ApiKey,
    pub secret: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    pub version: String,
    /// A development server: the only kind whose UI accepts a key handed over in the address.
    #[serde(default)]
    pub dev_mode: bool,
    /// Which optional features the server has switched on.
    #[serde(default)]
    pub features: Features,
    /// How money and dates read when a budget does not say.
    #[serde(default)]
    pub locale: Locale,
    /// How far the budget months and the reports reach.
    #[serde(default)]
    pub views: Views,
}

/// The server's optional features; each is off unless its settings switch it on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Features {
    /// The background schedule. Off, banks sync only when someone asks.
    pub worker: bool,
    pub bank_sync: bool,
    pub categorizer: bool,
    pub auto_apply: bool,
    /// The worker writes snapshots of the data directory.
    pub backups: bool,
    /// The server exports traces.
    pub tracing: bool,
    /// Browser monitoring is configured; `GET /api/v1/rum-config` then carries its settings.
    pub rum: bool,
    /// Changes can be proposed and wait in the inbox for a person's approval.
    pub proposals: bool,
    /// Subscriptions and bills are tracked over the budget's schedules.
    pub recurring: bool,
    /// Forwarded mail is read, matched to transactions or made into them.
    pub mail: bool,
    /// Reference documents give the model context and run jobs that end in proposals.
    pub reference: bool,
    /// The chat that reads the budget and proposes changes.
    pub assistant: bool,
    /// MCP clients may read budgets at `/mcp` and suggest changes as proposals.
    pub mcp: bool,
}

/// How categories are suggested. Off, suggestions come from the budget's history alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Categorizer {
    pub enabled: bool,
    pub model: Option<String>,
    /// The confidence, 0 to 100, from which a suggestion reads as sure.
    pub sure_confidence: u8,
    pub auto_apply: bool,
    /// Suggestions at or above it are applied without asking, when `auto_apply` is on.
    pub auto_apply_confidence: u8,
}
