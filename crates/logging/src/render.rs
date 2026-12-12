use crate::Level;
use crate::record::Record;
use chrono::DateTime;
use serde_json::{Map, Value};

/// How a record is written to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// One readable line.
    Text,
    /// One JSON object, for a log collector.
    Json,
}

const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";

fn color(level: Level) -> &'static str {
    match level {
        Level::Trace => "\x1b[35m",
        Level::Debug => "\x1b[34m",
        Level::Info => "\x1b[32m",
        Level::Warn => "\x1b[33m",
        Level::Error => "\x1b[31m",
    }
}

fn timestamp(at_ms: i64) -> String {
    DateTime::from_timestamp_millis(at_ms)
        .map(|time| time.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}

/// One record as one line with its newline. `is_colored` applies to text only, and only a
/// terminal asks for it: a collector must never see an escape code.
pub(crate) fn render(record: &Record, format: Format, is_colored: bool) -> String {
    let mut line = match format {
        Format::Text => text(record, is_colored),
        Format::Json => json(record),
    };
    line.push('\n');
    line
}

fn text(record: &Record, is_colored: bool) -> String {
    let level = record.level.as_str().to_ascii_uppercase();
    let mut line = if is_colored {
        let paint = color(record.level);
        let at = timestamp(record.at_ms);
        format!(
            "{DIM}{at}{RESET} {paint}{level:>5}{RESET} {DIM}{}:{RESET} {}",
            record.target, record.message
        )
    } else {
        format!(
            "{} {level:>5} {}: {}",
            timestamp(record.at_ms),
            record.target,
            record.message
        )
    };
    for (key, value) in &record.fields {
        line.push(' ');
        line.push_str(key);
        line.push('=');
        match value {
            Value::String(text) if is_bare(text) => line.push_str(text),
            Value::String(text) => line.push_str(&format!("{text:?}")),
            other => line.push_str(&other.to_string()),
        }
    }
    line
}

/// Whether a value reads unambiguously without quotes.
fn is_bare(text: &str) -> bool {
    !text.is_empty()
        && !text
            .chars()
            .any(|character| character.is_whitespace() || matches!(character, '"' | '='))
}

/// The fields beside the four fixed keys, which a field of the same name never replaces.
fn json(record: &Record) -> String {
    let mut object = Map::new();
    for (key, value) in &record.fields {
        object.insert(key.clone(), value.clone());
    }
    object.insert(
        "timestamp".to_owned(),
        Value::String(timestamp(record.at_ms)),
    );
    object.insert(
        "level".to_owned(),
        Value::String(record.level.as_str().to_owned()),
    );
    object.insert("target".to_owned(), Value::String(record.target.clone()));
    object.insert("message".to_owned(), Value::String(record.message.clone()));
    Value::Object(object).to_string()
}
