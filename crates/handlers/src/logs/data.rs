use fgbudget_auth::Actor;
use fgbudget_guards::ensure_admin;
use fgbudget_logging::{Level, LogEntry, LogOrder as Order};
use fgbudget_wire::{LogEntryData, LogLevel, LogOrder};
use fgbudget_wire_meta::ApiError;
use serde_json::Value;

const REQUEST_ID_FIELD: &str = "request_id";

pub(crate) fn level_of(level: LogLevel) -> Level {
    match level {
        LogLevel::Trace => Level::Trace,
        LogLevel::Debug => Level::Debug,
        LogLevel::Info => Level::Info,
        LogLevel::Warn => Level::Warn,
        LogLevel::Error => Level::Error,
    }
}

pub(crate) fn order_of(order: LogOrder) -> Order {
    match order {
        LogOrder::Newest => Order::NewestFirst,
        LogOrder::Oldest => Order::OldestFirst,
    }
}

fn level_data(level: Level) -> LogLevel {
    match level {
        Level::Trace => LogLevel::Trace,
        Level::Debug => LogLevel::Debug,
        Level::Info => LogLevel::Info,
        Level::Warn => LogLevel::Warn,
        Level::Error => LogLevel::Error,
    }
}

pub(crate) fn entry_data(mut entry: LogEntry) -> LogEntryData {
    let request_id = match entry.fields.remove(REQUEST_ID_FIELD) {
        Some(Value::String(id)) => Some(id),
        _ => None,
    };
    LogEntryData {
        seq: entry.seq,
        at_ms: entry.at_ms,
        level: level_data(entry.level),
        target: entry.target,
        message: entry.message,
        request_id,
        fields: entry.fields,
    }
}

/// Ensures an admin is asking: a log line can name any user and any budget.
pub(crate) fn ensure_reader(actor: &Actor) -> Result<(), ApiError> {
    ensure_admin(actor).map_err(|_| ApiError::unauthorized("Only an admin may read the log"))
}

/// Ensures a range of time ends no earlier than it starts.
pub(crate) fn ensure_range(since: Option<i64>, until: Option<i64>) -> Result<(), ApiError> {
    match (since, until) {
        (Some(since), Some(until)) if until < since => {
            Err(ApiError::invalid("Until must not be before since"))
        }
        _ => Ok(()),
    }
}
