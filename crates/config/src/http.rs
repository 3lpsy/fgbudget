use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

const DEFAULT_COMPRESSION_MIN_BYTES: u16 = 1024;
const DEFAULT_REQUEST_TIMEOUT_SECS: u64 = 60;
const DEFAULT_LONG_REQUEST_TIMEOUT_SECS: u64 = 300;
/// Every JSON body the protocol or the API sends is far smaller.
const DEFAULT_MAX_JSON_BODY_BYTES: usize = 1024 * 1024;
const DEFAULT_MAX_CONCURRENT_REQUESTS: usize = 256;
const DEFAULT_HEADER_READ_TIMEOUT_SECS: u64 = 30;
/// Above the 60 seconds a front such as nginx keeps an idle upstream connection by default,
/// so the front, not the server, closes one it pools.
const DEFAULT_KEEP_ALIVE_TIMEOUT_SECS: u64 = 75;
const DEFAULT_MAX_CONNECTIONS: u32 = 1024;

/// The `[http]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct HttpFile {
    pub compression: Option<bool>,
    pub compression_min_bytes: Option<u16>,
    pub request_timeout_secs: Option<u64>,
    pub long_request_timeout_secs: Option<u64>,
    pub max_json_body_bytes: Option<usize>,
    pub max_concurrent_requests: Option<usize>,
    pub header_read_timeout_secs: Option<u64>,
    pub keep_alive_timeout_secs: Option<u64>,
    pub max_connections: Option<u32>,
}

/// The `[http]` settings: how answers are delivered, how long a request may take and how long
/// a connection may keep the server waiting for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Http {
    /// Compress JSON answers and the web UI's files for a client that accepts it.
    pub compression: bool,
    /// An answer smaller than this is sent as it is.
    pub compression_min_bytes: u16,
    /// How long a request may take before it is answered 503.
    pub request_timeout_secs: u64,
    /// The same for the routes that carry a budget file or a batch of sync messages.
    pub long_request_timeout_secs: u64,
    /// The largest JSON body. Budget files and sync requests have their route's own limit.
    pub max_json_body_bytes: usize,
    /// Requests answered at once; one more waits for a place.
    pub max_concurrent_requests: usize,
    /// How long a new connection has to send its first request's headers.
    pub header_read_timeout_secs: u64,
    /// How long an answered connection may wait for its next request's headers.
    pub keep_alive_timeout_secs: u64,
    /// Connections open at once; one more is accepted when one closes.
    pub max_connections: u32,
}

impl Default for Http {
    fn default() -> Self {
        Self {
            compression: true,
            compression_min_bytes: DEFAULT_COMPRESSION_MIN_BYTES,
            request_timeout_secs: DEFAULT_REQUEST_TIMEOUT_SECS,
            long_request_timeout_secs: DEFAULT_LONG_REQUEST_TIMEOUT_SECS,
            max_json_body_bytes: DEFAULT_MAX_JSON_BODY_BYTES,
            max_concurrent_requests: DEFAULT_MAX_CONCURRENT_REQUESTS,
            header_read_timeout_secs: DEFAULT_HEADER_READ_TIMEOUT_SECS,
            keep_alive_timeout_secs: DEFAULT_KEEP_ALIVE_TIMEOUT_SECS,
            max_connections: DEFAULT_MAX_CONNECTIONS,
        }
    }
}

pub(crate) fn resolve(file: HttpFile, env: &Env) -> Result<Http, ConfigError> {
    let request_timeout_secs = env.number(
        "FGBUDGET_HTTP_REQUEST_TIMEOUT_SECS",
        file.request_timeout_secs,
        DEFAULT_REQUEST_TIMEOUT_SECS,
        1..=3600,
    )?;
    let long_request_timeout_secs = env.number(
        "FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS",
        file.long_request_timeout_secs,
        DEFAULT_LONG_REQUEST_TIMEOUT_SECS,
        1..=3600,
    )?;
    // A budget file takes longer than a JSON answer, never less.
    if long_request_timeout_secs < request_timeout_secs {
        return Err(ConfigError::new(
            "FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS is below FGBUDGET_HTTP_REQUEST_TIMEOUT_SECS",
        ));
    }
    Ok(Http {
        compression: env.setting("FGBUDGET_HTTP_COMPRESSION", file.compression, true)?,
        compression_min_bytes: env.number(
            "FGBUDGET_HTTP_COMPRESSION_MIN_BYTES",
            file.compression_min_bytes,
            DEFAULT_COMPRESSION_MIN_BYTES,
            0..=u16::MAX,
        )?,
        request_timeout_secs,
        long_request_timeout_secs,
        max_json_body_bytes: env.number(
            "FGBUDGET_HTTP_MAX_JSON_BODY_BYTES",
            file.max_json_body_bytes,
            DEFAULT_MAX_JSON_BODY_BYTES,
            1024..=64 * 1024 * 1024,
        )?,
        max_concurrent_requests: env.number(
            "FGBUDGET_HTTP_MAX_CONCURRENT_REQUESTS",
            file.max_concurrent_requests,
            DEFAULT_MAX_CONCURRENT_REQUESTS,
            1..=65_536,
        )?,
        header_read_timeout_secs: env.number(
            "FGBUDGET_HTTP_HEADER_READ_TIMEOUT_SECS",
            file.header_read_timeout_secs,
            DEFAULT_HEADER_READ_TIMEOUT_SECS,
            1..=600,
        )?,
        keep_alive_timeout_secs: env.number(
            "FGBUDGET_HTTP_KEEP_ALIVE_TIMEOUT_SECS",
            file.keep_alive_timeout_secs,
            DEFAULT_KEEP_ALIVE_TIMEOUT_SECS,
            1..=3600,
        )?,
        max_connections: env.number(
            "FGBUDGET_HTTP_MAX_CONNECTIONS",
            file.max_connections,
            DEFAULT_MAX_CONNECTIONS,
            1..=65_536,
        )?,
    })
}
