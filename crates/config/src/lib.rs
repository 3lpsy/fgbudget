//! Resolves the server's settings: defaults < TOML file < `FGBUDGET_*` environment < flags.
//! Every value is validated here, and no error message repeats a configured value.

mod api;
mod assistant;
mod auth;
mod bridge;
mod budgets;
mod env;
mod environment;
mod file;
mod files;
mod http;
mod known;
mod load;
mod locale;
mod log;
mod mcp;
mod notices;
mod openid;
mod overrides;
mod preferences;
mod proposals;
mod recurring;
mod report;
mod retired;
mod rum;
mod saved;
mod secret;
mod secrets;
mod settings;
mod shape;
mod storage;
mod tracing;
mod urls;
mod version;
mod views;

pub use api::Api;
pub use assistant::{AssistantConfig, DEFAULT_ASSISTANT_RETENTION_DAYS};
pub use auth::{Auth, TokenExpiration, UserCreationMode};
pub use bridge::{
    BackupConfig, BankSyncConfig, Bridge, BulkConfig, CategorizerConfig, DEFAULT_BULK_MAX_ITEMS,
    InboxConfig, MailAiConfig, MailConfig, MailInboundConfig, MergeConfig, ModelEndpoint,
    ReferenceConfig, SimplefinConfig, WorkerConfig,
};
pub use chrono_tz::Tz;
pub use environment::Environment;
pub use files::check_files;
pub use http::Http;
pub use load::{load, load_with_report};
pub use locale::{Locale, NumberFormat};
pub use log::{Log, LogFormat, LogLevel};
pub use mcp::{Mcp, McpConsent, McpOAuth};
pub use notices::Notices;
pub use openid::OpenId;
pub use overrides::{ObserveOverrides, Overrides};
pub use preferences::LOCALE_PREFERENCES;
pub use proposals::{ActivityLog, Proposals};
pub use recurring::Recurring;
pub use report::{Report, ReportLine, Source};
pub use rum::Rum;
pub use saved::{SavedConfig, SettingValue, SettingsSnapshot};
pub use secret::{Secret, read_secret_file};
pub use secrets::SECRET_VARIABLES;
pub use settings::{Config, ConfigError};
pub use shape::{Bounds, Kind, Unit};
pub use storage::Storage;
pub use tracing::TracingSettings;
pub use urls::is_https_or_loopback;
pub use views::Views;

#[cfg(test)]
mod tests;
