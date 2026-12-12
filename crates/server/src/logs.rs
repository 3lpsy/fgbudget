use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use fgbudget_config::{Log, LogFormat, LogLevel};
use fgbudget_log_store::{LogStore, Retention, Running};
use fgbudget_logging::{Feed, Format, Level};

/// The stored log's file inside the data directory.
const STORE_FILE: &str = "logs.db";
/// Records that may wait for the store's writer; past it they are dropped and counted.
const STORE_QUEUE: usize = 8_192;

/// Applies the `[log]` settings: from here on every record is written as configured, the
/// recent ones are kept for the Logs page, and a slow statement is warned about.
pub(crate) fn start(config: &Log) {
    fgbudget_logging::configure(format(config.format), level(config.level));
    if let Some(buffer) = fgbudget_logging::buffer() {
        let events = usize::try_from(config.buffer_events).unwrap_or(usize::MAX);
        let bytes = usize::try_from(config.buffer_bytes).unwrap_or(usize::MAX);
        buffer.set_limits(events, bytes);
    }
    fgbudget_trace_context::set_slow_query_threshold(Duration::from_millis(config.slow_query_ms));
    let slow_outbound = Duration::from_millis(config.slow_outbound_ms);
    fgbudget_trace_context::set_slow_outbound_threshold(slow_outbound);
}

/// Starts queueing every record for the stored log, when it is kept. Asked for first, so
/// the lines of the start itself are stored once the writer runs.
pub(crate) fn feed(config: &Log) -> Option<Feed> {
    config
        .store_enabled
        .then(|| fgbudget_logging::feed(STORE_QUEUE))
        .flatten()
}

/// Opens the stored log (`log.store_enabled`), or none when it is not kept.
pub(crate) async fn open_store(
    config: &Log,
    data_dir: &Path,
) -> anyhow::Result<Option<Arc<LogStore>>> {
    if !config.store_enabled {
        return Ok(None);
    }
    let store = LogStore::open(&data_dir.join(STORE_FILE)).await;
    let store = store.context("could not open the log store")?;
    Ok(Some(Arc::new(store)))
}

/// Starts the store's writer over what was queued since `feed`.
pub(crate) fn write_store(config: &Log, store: Arc<LogStore>, feed: Feed) -> Running {
    let retention = Retention {
        days: config.store_days,
        bytes: config.store_bytes,
    };
    fgbudget_log_store::run(store, feed, retention)
}

fn format(format: LogFormat) -> Format {
    match format {
        LogFormat::Text => Format::Text,
        LogFormat::Json => Format::Json,
    }
}

fn level(level: LogLevel) -> Level {
    match level {
        LogLevel::Trace => Level::Trace,
        LogLevel::Debug => Level::Debug,
        LogLevel::Info => Level::Info,
        LogLevel::Warn => Level::Warn,
        LogLevel::Error => Level::Error,
    }
}
