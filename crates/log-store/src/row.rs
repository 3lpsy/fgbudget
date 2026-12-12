use fgbudget_logging::{Level, LogEntry};
use sea_orm::sqlx::Row;
use sea_orm::sqlx::sqlite::SqliteRow;
use serde_json::{Map, Value};

pub(crate) const REQUEST_ID_FIELD: &str = "request_id";

/// A level as the file keeps it: least first, so "at least warn" is one comparison.
pub(crate) fn level_number(level: Level) -> i64 {
    match level {
        Level::Trace => 0,
        Level::Debug => 1,
        Level::Info => 2,
        Level::Warn => 3,
        Level::Error => 4,
    }
}

fn level_of(number: i64) -> Level {
    match number {
        0 => Level::Trace,
        1 => Level::Debug,
        2 => Level::Info,
        3 => Level::Warn,
        _ => Level::Error,
    }
}

/// A record's request, when it was logged inside one.
pub(crate) fn request_id(entry: &LogEntry) -> Option<&str> {
    entry.fields.get(REQUEST_ID_FIELD).and_then(Value::as_str)
}

/// One stored row as the record it was. Its `seq` is the row's id, which keeps rising
/// across restarts.
pub(crate) fn entry(row: &SqliteRow) -> LogEntry {
    let fields: String = row.try_get("fields").unwrap_or_default();
    let id: i64 = row.try_get("id").unwrap_or_default();
    LogEntry {
        seq: u64::try_from(id).unwrap_or_default(),
        at_ms: row.try_get("at_ms").unwrap_or_default(),
        level: level_of(row.try_get("level").unwrap_or_default()),
        target: row.try_get("target").unwrap_or_default(),
        message: row.try_get("message").unwrap_or_default(),
        fields: serde_json::from_str::<Map<String, Value>>(&fields).unwrap_or_default(),
    }
}
