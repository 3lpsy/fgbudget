use std::net::SocketAddr;
use std::path::PathBuf;

use crate::{LogFormat, LogLevel, TokenExpiration, UserCreationMode};

/// The settings given as flags, one per key: each wins over its `FGBUDGET_*` variable and the
/// config file. `fgbudget-server`'s `ServeArgs` fills it.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub config: Option<PathBuf>,
    pub listen: Option<SocketAddr>,
    pub data_dir: Option<PathBuf>,
    pub actual_version: Option<String>,
    pub ui_dir: Option<PathBuf>,
    pub log_format: Option<LogFormat>,
    pub log_level: Option<LogLevel>,
    pub public_url: Option<String>,
    pub client_address_header: Option<String>,
    pub default_budget: Option<String>,
    pub timezone: Option<String>,
    pub declared_dir: Option<PathBuf>,
    pub declared_amounts_file: Option<PathBuf>,
    pub declared_people_file: Option<PathBuf>,
    pub auth_token_expiration: Option<TokenExpiration>,
    pub auth_user_creation_mode: Option<UserCreationMode>,
    pub openid_issuer: Option<String>,
    pub openid_client_id: Option<String>,
    pub openid_client_secret_file: Option<PathBuf>,
    pub openid_ca_file: Option<PathBuf>,
    pub observe: ObserveOverrides,
}

/// The flags of what the server tells about itself: the log's thresholds and buffer, the
/// notices feed, trace export and browser monitoring.
#[derive(Debug, Clone, Default)]
pub struct ObserveOverrides {
    pub log_slow_request_ms: Option<u64>,
    pub log_slow_query_ms: Option<u64>,
    pub log_slow_outbound_ms: Option<u64>,
    pub log_buffer_events: Option<u32>,
    pub log_buffer_bytes: Option<u64>,
    pub log_store_enabled: Option<bool>,
    pub log_store_days: Option<u32>,
    pub log_store_bytes: Option<u64>,
    pub notices_max_age_days: Option<u32>,
    pub notices_max_count: Option<u32>,
    pub tracing_enabled: Option<bool>,
    pub tracing_endpoint: Option<String>,
    pub tracing_headers_file: Option<PathBuf>,
    pub tracing_sample_rate: Option<f64>,
    pub tracing_service_name: Option<String>,
    pub tracing_environment: Option<String>,
    pub ui_rum_enabled: Option<bool>,
    pub ui_rum_organization: Option<String>,
    pub ui_rum_client_token: Option<String>,
    pub ui_rum_site: Option<String>,
    pub ui_rum_service: Option<String>,
    pub ui_rum_env: Option<String>,
    pub ui_rum_session_sample_rate: Option<u8>,
}
