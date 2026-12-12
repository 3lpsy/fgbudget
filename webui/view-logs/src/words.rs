use fgbudget_webui_model::{Date, LogEntry, LogLevel};
use serde_json::Value;

/// The level filter's choices, least first: the value the API takes and what it means.
pub(crate) const LEVEL_CHOICES: [(&str, &str); 4] = [
    ("", "Everything"),
    ("info", "Without debug detail"),
    ("warn", "Warnings and errors"),
    ("error", "Errors only"),
];

/// A record's level as the word beside it.
pub(crate) fn level_word(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Error => "Error",
        LogLevel::Warn => "Warning",
        LogLevel::Info => "Info",
        LogLevel::Debug => "Debug",
        LogLevel::Trace => "Trace",
    }
}

/// The viewer's time of day to the second: `12:34:56`.
pub(crate) fn time_of_day(at_ms: i64, offset_seconds: i64) -> String {
    let in_day = (at_ms.div_euclid(1_000) + offset_seconds).rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        in_day / 3_600,
        in_day / 60 % 60,
        in_day % 60
    )
}

/// The viewer's day of a record, as `Nov 15`, when it is not today.
pub(crate) fn day_before(at_ms: i64, offset_seconds: i64, today: Date) -> Option<String> {
    let day = Date::from_days((at_ms.div_euclid(1_000) + offset_seconds).div_euclid(86_400));
    (day != today).then(|| day.short())
}

/// A record's fields as name and value, a string without its quotes.
pub(crate) fn field_pairs(entry: &LogEntry) -> Vec<(String, String)> {
    entry
        .fields
        .iter()
        .map(|(name, value)| match value {
            Value::String(text) => (name.clone(), text.clone()),
            other => (name.clone(), other.to_string()),
        })
        .collect()
}

/// The order control's choices: the value it holds and what it says.
pub(crate) const ORDER_CHOICES: [(&str, &str); 2] =
    [("newest", "Newest first"), ("oldest", "Oldest first")];
