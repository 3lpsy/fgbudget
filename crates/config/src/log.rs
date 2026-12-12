use std::str::FromStr;

use serde::Deserialize;

use crate::env::Env;
use crate::file::LogFile;
use crate::report::Shown;
use crate::{ConfigError, Overrides};

/// How a record is written to standard error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    Text,
    Json,
}

impl FromStr for LogFormat {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            _ => Err(()),
        }
    }
}

/// The least a record must matter to be logged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl FromStr for LogLevel {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "trace" => Ok(Self::Trace),
            "debug" => Ok(Self::Debug),
            "info" => Ok(Self::Info),
            "warn" => Ok(Self::Warn),
            "error" => Ok(Self::Error),
            _ => Err(()),
        }
    }
}

/// The `[log]` settings: what is logged and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Log {
    pub format: LogFormat,
    pub level: LogLevel,
    /// A request slower than this is warned about; 0 never warns.
    pub slow_request_ms: u64,
    /// A database statement slower than this is warned about; 0 never warns.
    pub slow_query_ms: u64,
    /// A call to another service (the provider, the bank bridge, the bucket, the model) slower
    /// than this is warned about; 0 never warns.
    pub slow_outbound_ms: u64,
    /// How many recent records are kept in memory for the Logs page; 0 keeps none.
    pub buffer_events: u32,
    /// The most memory those records may take.
    pub buffer_bytes: u64,
    /// Whether records are also kept in `logs.db` in the data directory, past a restart.
    pub store_enabled: bool,
    /// Days a stored record is kept.
    pub store_days: u32,
    /// The most the store's file may hold.
    pub store_bytes: u64,
}

const DEFAULT_SLOW_REQUEST_MS: u64 = 1_000;
const DEFAULT_SLOW_QUERY_MS: u64 = 200;
// A bank bridge or a local model routinely takes seconds; half a minute is not routine.
const DEFAULT_SLOW_OUTBOUND_MS: u64 = 30_000;
const DEFAULT_BUFFER_EVENTS: u32 = 2_000;
const DEFAULT_BUFFER_BYTES: u64 = 1024 * 1024;
const BUFFER_EVENTS_LIMIT: u32 = 100_000;
const BUFFER_BYTES_LIMIT: u64 = 64 * 1024 * 1024;
const DEFAULT_STORE_DAYS: u32 = 14;
const DEFAULT_STORE_BYTES: u64 = 256 * 1024 * 1024;
const STORE_DAYS_LIMIT: u32 = 3_650;
const STORE_BYTES_FLOOR: u64 = 1024 * 1024;
const STORE_BYTES_LIMIT: u64 = 64 * 1024 * 1024 * 1024;
/// Ten minutes: past it a threshold is a typo, not a setting.
const SLOW_LIMIT_MS: u64 = 600_000;

/// JSON unless told otherwise: the server runs under a log collector far more than a terminal.
pub(crate) fn resolve(args: &Overrides, file: LogFile, env: &Env) -> Result<Log, ConfigError> {
    let format = env
        .choose_or(
            args.log_format,
            "FGBUDGET_LOG_FORMAT",
            file.format,
            LogFormat::Json,
        )
        .map_err(|_| ConfigError::new("log.format must be text or json"))?;
    let level = env
        .choose_or(
            args.log_level,
            "FGBUDGET_LOG_LEVEL",
            file.level,
            LogLevel::Info,
        )
        .map_err(|_| ConfigError::new("log.level must be trace, debug, info, warn or error"))?;
    let observe = &args.observe;
    let slow_request_ms = env.choose_or(
        observe.log_slow_request_ms,
        "FGBUDGET_LOG_SLOW_REQUEST_MS",
        file.slow_request_ms,
        DEFAULT_SLOW_REQUEST_MS,
    )?;
    let slow_query_ms = env.choose_or(
        observe.log_slow_query_ms,
        "FGBUDGET_LOG_SLOW_QUERY_MS",
        file.slow_query_ms,
        DEFAULT_SLOW_QUERY_MS,
    )?;
    let slow_outbound_ms = env.choose_or(
        observe.log_slow_outbound_ms,
        "FGBUDGET_LOG_SLOW_OUTBOUND_MS",
        file.slow_outbound_ms,
        DEFAULT_SLOW_OUTBOUND_MS,
    )?;
    let buffer_events = env.choose_or(
        observe.log_buffer_events,
        "FGBUDGET_LOG_BUFFER_EVENTS",
        file.buffer_events,
        DEFAULT_BUFFER_EVENTS,
    )?;
    let buffer_bytes = env.choose_or(
        observe.log_buffer_bytes,
        "FGBUDGET_LOG_BUFFER_BYTES",
        file.buffer_bytes,
        DEFAULT_BUFFER_BYTES,
    )?;
    let store_enabled = env.choose_or(
        observe.log_store_enabled,
        "FGBUDGET_LOG_STORE_ENABLED",
        file.store_enabled,
        false,
    )?;
    let store_days = env.choose_or(
        observe.log_store_days,
        "FGBUDGET_LOG_STORE_DAYS",
        file.store_days,
        DEFAULT_STORE_DAYS,
    )?;
    let store_bytes = env.choose_or(
        observe.log_store_bytes,
        "FGBUDGET_LOG_STORE_BYTES",
        file.store_bytes,
        DEFAULT_STORE_BYTES,
    )?;
    if !(1..=STORE_DAYS_LIMIT).contains(&store_days) {
        return Err(ConfigError::new("log.store_days must be 1 to 3650"));
    }
    if !(STORE_BYTES_FLOOR..=STORE_BYTES_LIMIT).contains(&store_bytes) {
        return Err(ConfigError::new(
            "log.store_bytes must be 1048576 to 68719476736",
        ));
    }
    if slow_request_ms > SLOW_LIMIT_MS || slow_query_ms > SLOW_LIMIT_MS {
        return Err(ConfigError::new(
            "log.slow_request_ms and log.slow_query_ms must be at most 600000",
        ));
    }
    if slow_outbound_ms > SLOW_LIMIT_MS {
        return Err(ConfigError::new(
            "log.slow_outbound_ms must be at most 600000",
        ));
    }
    if buffer_events > BUFFER_EVENTS_LIMIT {
        return Err(ConfigError::new("log.buffer_events must be at most 100000"));
    }
    if !(1024..=BUFFER_BYTES_LIMIT).contains(&buffer_bytes) {
        return Err(ConfigError::new(
            "log.buffer_bytes must be 1024 to 67108864",
        ));
    }
    Ok(Log {
        format,
        level,
        slow_request_ms,
        slow_query_ms,
        slow_outbound_ms,
        buffer_events,
        buffer_bytes,
        store_enabled,
        store_days,
        store_bytes,
    })
}

impl Shown for LogFormat {
    fn shown(&self) -> String {
        match self {
            Self::Text => "text",
            Self::Json => "json",
        }
        .to_owned()
    }
}

impl LogLevel {
    /// The name as the setting spells it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

impl Shown for LogLevel {
    fn shown(&self) -> String {
        self.as_str().to_owned()
    }
}
