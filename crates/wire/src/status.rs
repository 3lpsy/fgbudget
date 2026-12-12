use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// One background job. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobData {
    pub name: String,
    pub enabled: bool,
    /// A run is under way.
    pub running: bool,
    pub last_run_at: Option<i64>,
    /// Whether the last finished run succeeded; `null` until one has.
    pub last_ok: Option<bool>,
    pub next_run_at: Option<i64>,
}

/// One step of one budget's run. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetJobData {
    /// `bank-sync`, `mail`, `inbox` or `recurring`.
    pub name: String,
    pub last_run_at: Option<i64>,
    /// Whether that budget's last finished run of the step succeeded; `null` until one has.
    pub last_ok: Option<bool>,
    /// `null` while the schedule is off: the budget then runs only when asked.
    pub next_run_at: Option<i64>,
}

/// The jobs of one budget the caller may open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetJobsData {
    pub budget_id: String,
    /// A run of this budget is under way.
    pub running: bool,
    pub jobs: Vec<BudgetJobData>,
}

/// How full the in-memory log behind the Logs page is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogBufferData {
    pub events: u64,
    pub bytes: u64,
}

/// What the server is doing: its jobs and a few facts about the process. Never an address
/// or a secret. The `*_enabled` fields and `ai_model` are deprecated: they repeat
/// `About.features` and `Categorizer.model`, are filled from the same list, and will go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusData {
    pub worker_enabled: bool,
    pub bank_sync_enabled: bool,
    pub receipt_inbox_enabled: bool,
    pub ai_categorization_enabled: bool,
    /// The model that suggests categories, when AI categorization is on.
    pub ai_model: Option<String>,
    pub tracing_enabled: bool,
    pub rum_enabled: bool,
    /// Each job's last run on any budget.
    pub jobs: Vec<JobData>,
    /// The per-budget steps, one entry a budget the caller may open; empty without the
    /// bridge services.
    #[serde(default)]
    pub budgets: Vec<BudgetJobsData>,
    /// Budget files open in memory now, and the most kept open between requests.
    #[serde(default)]
    pub open_budgets: u64,
    #[serde(default)]
    pub open_budget_capacity: u64,
    /// Whole seconds since the server started.
    #[serde(default)]
    pub uptime_secs: u64,
    #[serde(default)]
    pub log_buffer: LogBufferData,
}

impl ResponsableData for StatusData {}
