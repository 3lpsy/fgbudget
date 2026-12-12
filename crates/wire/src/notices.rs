use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

/// How much a notice matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
}

impl NoticeSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Info, Self::Warning, Self::Error]
            .into_iter()
            .find(|severity| severity.as_str() == value)
    }
}

/// One notice of the feed. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeData {
    pub id: i64,
    pub severity: NoticeSeverity,
    /// The part of the server it comes from, such as `bank-sync`.
    pub source: String,
    /// A stable name for the kind of failure.
    pub code: String,
    pub message: String,
    /// The budget it is about, or `null` for the server itself.
    pub budget_id: Option<String>,
    /// What else is known: a JSON object, never a credential.
    pub detail: Option<serde_json::Value>,
    /// How many times it was reported.
    pub count: u64,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub is_read: bool,
}

impl ResponsableData for NoticeData {}

/// The count behind the badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeCountData {
    pub unread: u64,
}

impl ResponsableData for NoticeCountData {}

fn default_size() -> u32 {
    10
}

/// `GET /notices`: the page and what narrows it.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeQuery {
    #[serde(default)]
    #[validate(range(max = 65536, message = "Page must be at most 65536"))]
    pub page: u32,
    #[serde(default = "default_size")]
    #[validate(range(min = 1, max = 1000, message = "Size must be between 1 and 1000"))]
    pub size: u32,
    pub severity: Option<NoticeSeverity>,
    #[validate(length(min = 1, max = 32, message = "Source must be 1 to 32 characters"))]
    pub source: Option<String>,
    /// Only the notices nobody has read.
    #[serde(default)]
    pub unread: bool,
}
