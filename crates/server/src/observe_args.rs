use std::path::PathBuf;

use clap::Args;
use fgbudget_config::ObserveOverrides;

/// The flags of what the server tells about itself: the log's thresholds and buffer, the
/// notices feed, trace export and browser monitoring.
#[derive(Debug, Clone, Default, Args)]
pub struct ObserveArgs {
    /// Warn about a request slower than this many milliseconds; 0 never warns.
    #[arg(long, value_name = "MS")]
    pub log_slow_request_ms: Option<u64>,
    /// Warn about a database statement slower than this many milliseconds; 0 never warns.
    #[arg(long, value_name = "MS")]
    pub log_slow_query_ms: Option<u64>,
    /// Warn about an outbound call slower than this many milliseconds; 0 never warns.
    #[arg(long, value_name = "MS")]
    pub log_slow_outbound_ms: Option<u64>,
    /// How many recent log records the Logs page can show; 0 keeps none.
    #[arg(long, value_name = "COUNT")]
    pub log_buffer_events: Option<u32>,
    /// The most memory those records may take, in bytes.
    #[arg(long, value_name = "BYTES")]
    pub log_buffer_bytes: Option<u64>,
    /// Keep the log in the data directory, past a restart. Off unless set.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    pub log_store_enabled: Option<bool>,
    /// Days a stored log record is kept.
    #[arg(long, value_name = "DAYS")]
    pub log_store_days: Option<u32>,
    /// The most the stored log may hold, in bytes.
    #[arg(long, value_name = "BYTES")]
    pub log_store_bytes: Option<u64>,
    /// Days a notice is kept after it was last seen.
    #[arg(long, value_name = "DAYS")]
    pub notices_max_age_days: Option<u32>,
    /// The most notices kept.
    #[arg(long, value_name = "COUNT")]
    pub notices_max_count: Option<u32>,
    /// Export traces to an OTLP/HTTP collector.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    pub tracing_enabled: Option<bool>,
    /// The collector's complete HTTPS traces URL, without credentials.
    #[arg(long, value_name = "URL")]
    pub tracing_endpoint: Option<String>,
    /// A private JSON file of the headers each export carries.
    #[arg(long, value_name = "PATH")]
    pub tracing_headers_file: Option<PathBuf>,
    /// The share of traces kept, from 0 to 1.
    #[arg(long, value_name = "RATIO")]
    pub tracing_sample_rate: Option<f64>,
    #[arg(long, value_name = "NAME")]
    pub tracing_service_name: Option<String>,
    #[arg(long, value_name = "NAME")]
    pub tracing_environment: Option<String>,
    /// Monitor the web UI in the browser. Off unless set.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", value_name = "BOOL")]
    pub ui_rum_enabled: Option<bool>,
    #[arg(long, value_name = "NAME")]
    pub ui_rum_organization: Option<String>,
    /// The browser's ingest token. Every viewer of the UI can read it.
    #[arg(long, value_name = "TOKEN")]
    pub ui_rum_client_token: Option<String>,
    /// The ingest host with an optional port; unset means the page's own origin.
    #[arg(long, value_name = "HOST")]
    pub ui_rum_site: Option<String>,
    #[arg(long, value_name = "NAME")]
    pub ui_rum_service: Option<String>,
    #[arg(long, value_name = "NAME")]
    pub ui_rum_env: Option<String>,
    /// The percentage of browser sessions monitored, 0 to 100.
    #[arg(long, value_name = "PERCENT")]
    pub ui_rum_session_sample_rate: Option<u8>,
}

impl ObserveArgs {
    pub(crate) fn into_overrides(self) -> ObserveOverrides {
        ObserveOverrides {
            log_slow_request_ms: self.log_slow_request_ms,
            log_slow_query_ms: self.log_slow_query_ms,
            log_slow_outbound_ms: self.log_slow_outbound_ms,
            log_buffer_events: self.log_buffer_events,
            log_buffer_bytes: self.log_buffer_bytes,
            log_store_enabled: self.log_store_enabled,
            log_store_days: self.log_store_days,
            log_store_bytes: self.log_store_bytes,
            notices_max_age_days: self.notices_max_age_days,
            notices_max_count: self.notices_max_count,
            tracing_enabled: self.tracing_enabled,
            tracing_endpoint: self.tracing_endpoint,
            tracing_headers_file: self.tracing_headers_file,
            tracing_sample_rate: self.tracing_sample_rate,
            tracing_service_name: self.tracing_service_name,
            tracing_environment: self.tracing_environment,
            ui_rum_enabled: self.ui_rum_enabled,
            ui_rum_organization: self.ui_rum_organization,
            ui_rum_client_token: self.ui_rum_client_token,
            ui_rum_site: self.ui_rum_site,
            ui_rum_service: self.ui_rum_service,
            ui_rum_env: self.ui_rum_env,
            ui_rum_session_sample_rate: self.ui_rum_session_sample_rate,
        }
    }
}
