use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

/// A log record's level, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

/// Which end of the log a page starts from: `newest` (the default) or `oldest`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogOrder {
    #[default]
    Newest,
    Oldest,
}

/// One recent log record. Fields that name a credential never reach the buffer it is read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntryData {
    /// Rises with each record: since the server started, or across restarts when the log
    /// is stored.
    pub seq: u64,
    /// Unix milliseconds.
    pub at_ms: i64,
    pub level: LogLevel,
    /// The module that logged it.
    pub target: String,
    pub message: String,
    /// The request it belongs to, when it was logged inside one.
    pub request_id: Option<String>,
    /// The record's other fields.
    pub fields: serde_json::Map<String, serde_json::Value>,
}

impl ResponsableData for LogEntryData {}

fn default_size() -> u32 {
    50
}

/// `GET /logs`: the page and what narrows it.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogQuery {
    #[serde(default)]
    #[validate(range(max = 65536, message = "Page must be at most 65536"))]
    pub page: u32,
    #[serde(default = "default_size")]
    #[validate(range(min = 1, max = 500, message = "Size must be between 1 and 500"))]
    pub size: u32,
    /// The least level wanted.
    pub level: Option<LogLevel>,
    /// Only records whose target starts with this.
    #[validate(length(min = 1, max = 128, message = "Target must be 1 to 128 characters"))]
    pub target: Option<String>,
    /// Looked for in the message and the fields, ignoring case.
    #[validate(length(min = 1, max = 128, message = "Text must be 1 to 128 characters"))]
    pub text: Option<String>,
    #[validate(length(min = 1, max = 64, message = "Request id must be 1 to 64 characters"))]
    pub request_id: Option<String>,
    /// Only records at or after this time, in Unix milliseconds.
    #[validate(range(min = 0, message = "Since must not be negative"))]
    pub since: Option<i64>,
    /// Only records at or before this time, in Unix milliseconds.
    #[validate(range(min = 0, message = "Until must not be negative"))]
    pub until: Option<i64>,
    #[serde(default)]
    pub order: LogOrder,
}
