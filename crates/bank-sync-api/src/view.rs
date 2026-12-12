use chrono::{DateTime, Utc};

pub use fgbudget_queries::BankInstitution as Institution;

/// A connection's state as the API names it (`docs/internal/API.md`, `sync.state`). `manual`
/// is an account without a connection, which bank sync never reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Working,
    Syncing,
    NeedsReconnect,
    Failed,
}

impl ConnectionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "ok",
            Self::Syncing => "syncing",
            Self::NeedsReconnect => "needs_reconnect",
            Self::Failed => "failed",
        }
    }
}

/// One institution a connection reaches, with how many of its linked accounts are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstitutionCount {
    pub name: String,
    pub domain: Option<String>,
    pub account_count: u32,
}

/// One linked account of a connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkView {
    pub external_id: String,
    pub external_name: String,
    /// The budget account.
    pub account_id: String,
    /// `YYYY-MM-DD`.
    pub sync_start: String,
    /// The bank's own balance at the last sync, in minor units.
    pub last_balance: Option<i64>,
    pub last_balance_at: Option<DateTime<Utc>>,
    /// None until a sync or the linking screen has read it.
    pub institution: Option<Institution>,
    /// The bridge's date for that balance: how fresh its copy of the bank's data was.
    pub balance_date: Option<DateTime<Utc>>,
    /// When a sync last added or changed a transaction of the account.
    pub last_change_at: Option<DateTime<Utc>>,
    /// The bridge's data was older than `stale_days` at the last sync: the feed is behind.
    pub is_feed_behind: bool,
}

/// A connection as `GET /api/v1/bank-connections` shows it, with its links for the account
/// list's `sync` field. The access URL is not part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionView {
    pub id: String,
    /// When it was linked: connections are listed oldest first, then by id.
    pub created_at: DateTime<Utc>,
    /// The connection's name: its institutions' names, or a neutral one while none is known.
    pub institution: String,
    /// The institutions of its linked accounts, by name.
    pub institutions: Vec<InstitutionCount>,
    pub state: ConnectionState,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub message: Option<String>,
    /// The linked budget accounts.
    pub account_ids: Vec<String>,
    pub links: Vec<LinkView>,
    /// The provider's notices of the last sync, cleaned for display.
    pub notices: Vec<String>,
}
