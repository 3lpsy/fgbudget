use serde_json::Value;

use crate::Level;
use crate::buffer::LogEntry;

/// Which end of the log a reader starts from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogOrder {
    #[default]
    NewestFirst,
    OldestFirst,
}

/// What a reader asks of the buffer. Every part narrows; the default matches everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogQuery {
    /// The least level wanted.
    pub level: Option<Level>,
    pub target_prefix: Option<String>,
    /// Looked for in the target, the message and the fields, ignoring case.
    pub text: Option<String>,
    pub request_id: Option<String>,
    /// Only records at or after this time, in Unix milliseconds.
    pub since_ms: Option<i64>,
    /// Only records at or before this time, in Unix milliseconds.
    pub until_ms: Option<i64>,
}

impl LogQuery {
    pub(crate) fn is_match(&self, entry: &LogEntry) -> bool {
        self.level.is_none_or(|level| entry.level >= level)
            && self.since_ms.is_none_or(|since| entry.at_ms >= since)
            && self.until_ms.is_none_or(|until| entry.at_ms <= until)
            && self
                .target_prefix
                .as_deref()
                .is_none_or(|prefix| entry.target.starts_with(prefix))
            && self
                .request_id
                .as_deref()
                .is_none_or(|id| entry.fields.get("request_id").and_then(Value::as_str) == Some(id))
            && self
                .text
                .as_deref()
                .is_none_or(|text| is_text_found(entry, text))
    }
}

fn is_text_found(entry: &LogEntry, text: &str) -> bool {
    let needle = text.to_lowercase();
    entry.message.to_lowercase().contains(&needle)
        || entry.target.to_lowercase().contains(&needle)
        || entry.fields.iter().any(|(name, value)| {
            name.contains(&needle) || value.to_string().to_lowercase().contains(&needle)
        })
}
