use serde::{Deserialize, Serialize};

use super::{BudgetJobs, Id, LogBufferUse};

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
}

impl NoticeSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }
}

/// Something that went wrong in the background, as the feed shows it. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub id: i64,
    pub severity: NoticeSeverity,
    /// The part of the server it comes from, such as `bank-sync`.
    pub source: String,
    pub code: String,
    pub message: String,
    /// The budget it is about; `None` for the server itself.
    pub budget_id: Option<Id>,
    /// What else is known, as a JSON object.
    pub detail: Option<serde_json::Value>,
    /// How many times it was reported.
    pub count: u64,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub is_read: bool,
}

/// The count behind the navigation's badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeCount {
    pub unread: u64,
}

/// A log record's level, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub const ALL: [Self; 5] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
    ];

    /// The word the API takes and a log line carries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == value)
    }
}

/// One recent record of the server's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    /// Unix milliseconds.
    pub at_ms: i64,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
    pub request_id: Option<String>,
    pub fields: serde_json::Map<String, serde_json::Value>,
}

/// What narrows the log and which end it is read from: the least level, a text to find, one
/// request, a range of time in Unix milliseconds (both ends inclusive), and the order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogFilter {
    pub level: Option<LogLevel>,
    pub text: String,
    pub request_id: String,
    pub since_ms: Option<i64>,
    pub until_ms: Option<i64>,
    /// Oldest first; newest first when unset.
    pub oldest_first: bool,
}

/// One background job of the server. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub name: String,
    pub enabled: bool,
    pub running: bool,
    pub last_run_at: Option<i64>,
    /// Whether the last finished run succeeded; `None` until one has.
    pub last_ok: Option<bool>,
    pub next_run_at: Option<i64>,
}

/// What the server is doing: its jobs and a few facts about the process. The `*_enabled`
/// fields and `ai_model` are deprecated: read `About.features` and `Categorizer.model`, which
/// the server fills from the same list. They stay on the wire until the pages moved over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerStatus {
    pub worker_enabled: bool,
    pub bank_sync_enabled: bool,
    pub ai_categorization_enabled: bool,
    pub ai_model: Option<String>,
    pub tracing_enabled: bool,
    pub rum_enabled: bool,
    /// Each job's last run on any budget.
    pub jobs: Vec<Job>,
    /// The per-budget steps, one entry a budget the signed-in person may open.
    #[serde(default)]
    pub budgets: Vec<BudgetJobs>,
    /// Budget files open in memory now, and the most kept open between requests.
    #[serde(default)]
    pub open_budgets: u64,
    #[serde(default)]
    pub open_budget_capacity: u64,
    /// Whole seconds since the server started.
    #[serde(default)]
    pub uptime_secs: u64,
    #[serde(default)]
    pub log_buffer: LogBufferUse,
}

/// `GET /api/v1/rum-config`: browser monitoring for a signed-in page, `None` while it is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumConfig {
    #[serde(default)]
    pub rum: Option<Rum>,
}

/// Browser monitoring as a deployment configured it. `site` empty means the page's own origin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rum {
    pub site: String,
    pub organization: String,
    pub client_token: String,
    pub service: String,
    pub env: String,
    pub version: String,
    pub session_sample_rate: u8,
    /// The server exports traces, so first-party API calls may carry a `traceparent`.
    #[serde(default)]
    pub tracing_enabled: bool,
    /// The commit the server was built from, when its build named one.
    #[serde(default)]
    pub source_revision: Option<String>,
}
