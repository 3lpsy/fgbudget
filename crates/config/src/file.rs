use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::api::ApiFile;
use crate::assistant::AssistantFile;
use crate::auth::AuthFile;
use crate::bridge::{
    BackupFile, BankSyncFile, BridgeFile, BulkFile, CategorizerFile, InboxFile, MailAiFile,
    MailFile, MergeFile, ReferenceFile, SimplefinFile, WorkerFile,
};
use crate::env::Env;
use crate::http::HttpFile;
use crate::locale::LocaleFile;
use crate::mcp::McpFile;
use crate::notices::NoticesFile;
use crate::openid::OpenIdFile;
use crate::proposals::{ActivityLogFile, ProposalsFile};
use crate::recurring::RecurringFile;
use crate::report::Source;
use crate::retired::ReceiptsFile;
use crate::rum::UiFile;
use crate::storage::StorageFile;
use crate::tracing::TelemetryFile;
use crate::views::ViewsFile;
use crate::{ConfigError, LogFormat, LogLevel};

const DEFAULT_FILE: &str = "config.toml";

/// The TOML file: every key optional, unknown keys refused.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct FileSettings {
    pub listen: Option<SocketAddr>,
    pub data_dir: Option<PathBuf>,
    pub actual_version: Option<String>,
    pub ui_dir: Option<PathBuf>,
    pub public_url: Option<String>,
    pub client_address_header: Option<String>,
    /// No flag and no variable set this: it must be written down in the file.
    pub dev_mode: Option<bool>,
    pub default_budget: Option<String>,
    pub timezone: Option<String>,
    pub declared_dir: Option<PathBuf>,
    pub declared_amounts_file: Option<PathBuf>,
    pub declared_people_file: Option<PathBuf>,
    pub log: LogFile,
    pub auth: AuthFile,
    pub openid: OpenIdFile,
    pub notices: NoticesFile,
    pub api: ApiFile,
    pub http: HttpFile,
    pub storage: StorageFile,
    pub telemetry: TelemetryFile,
    pub ui: UiFile,
    pub locale: LocaleFile,
    pub views: ViewsFile,
    pub worker: WorkerFile,
    pub backup: BackupFile,
    pub bank_sync: BankSyncFile,
    pub simplefin: SimplefinFile,
    pub categorizer: CategorizerFile,
    pub inbox: InboxFile,
    pub bulk: BulkFile,
    pub merge: MergeFile,
    /// Retired: read so a file that has it still loads.
    pub receipts: ReceiptsFile,
    pub mail: MailFile,
    pub mail_ai: MailAiFile,
    pub reference: ReferenceFile,
    pub proposals: ProposalsFile,
    pub activity_log: ActivityLogFile,
    pub recurring: RecurringFile,
    pub assistant: AssistantFile,
    pub mcp: McpFile,
}

impl FileSettings {
    /// The tables of bank sync, the inbox, received mail and the worker, taken out of the file.
    pub(crate) fn take_bridge(&mut self) -> BridgeFile {
        BridgeFile {
            worker: std::mem::take(&mut self.worker),
            backup: std::mem::take(&mut self.backup),
            bank_sync: std::mem::take(&mut self.bank_sync),
            simplefin: std::mem::take(&mut self.simplefin),
            categorizer: std::mem::take(&mut self.categorizer),
            inbox: std::mem::take(&mut self.inbox),
            bulk: std::mem::take(&mut self.bulk),
            merge: std::mem::take(&mut self.merge),
            mail: std::mem::take(&mut self.mail),
            mail_ai: std::mem::take(&mut self.mail_ai),
            reference: std::mem::take(&mut self.reference),
        }
    }
}

/// The `[log]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct LogFile {
    pub format: Option<LogFormat>,
    pub level: Option<LogLevel>,
    pub slow_request_ms: Option<u64>,
    pub slow_query_ms: Option<u64>,
    pub slow_outbound_ms: Option<u64>,
    pub buffer_events: Option<u32>,
    pub buffer_bytes: Option<u64>,
    pub store_enabled: Option<bool>,
    pub store_days: Option<u32>,
    pub store_bytes: Option<u64>,
}

// A named file must exist; `config.toml` in the working directory is used only when present.
pub(crate) fn read_file(
    explicit_path: Option<&Path>,
    env: &Env,
) -> Result<FileSettings, ConfigError> {
    read_with_values(explicit_path, env).map(|(file, _)| file)
}

pub(crate) fn read_with_values(
    explicit_path: Option<&Path>,
    env: &Env,
) -> Result<(FileSettings, std::collections::BTreeMap<String, String>), ConfigError> {
    let env_path = env.get("FGBUDGET_CONFIG").map(PathBuf::from);
    let default_path = Path::new(DEFAULT_FILE);
    let chosen = match (explicit_path, env_path.as_deref()) {
        (Some(path), _) => Some((path, Source::Flag)),
        (None, Some(path)) => Some((path, Source::Env)),
        (None, None) => default_path
            .exists()
            .then_some((default_path, Source::Default)),
    };
    let Some((path, source)) = chosen else {
        env.note("FGBUDGET_CONFIG", None, Source::Default);
        return Ok((FileSettings::default(), Default::default()));
    };
    env.note("FGBUDGET_CONFIG", Some(&path.to_path_buf()), source);
    let text = std::fs::read_to_string(path)
        .map_err(|_| ConfigError::new("could not read the config file"))?;
    // toml's own message quotes the offending text, so only the line is reported.
    let file = toml::from_str(&text).map_err(|error| {
        let line = error
            .span()
            .map(|span| text[..span.start].matches('\n').count() + 1);
        ConfigError::new(match line {
            Some(line) => format!("invalid config file at line {line}: unknown key or bad value"),
            None => "invalid config file: unknown key or bad value".into(),
        })
    })?;
    let raw: toml::Value =
        toml::from_str(&text).map_err(|_| ConfigError::new("invalid config file"))?;
    let mut values = std::collections::BTreeMap::new();
    configured_values("", &raw, &mut values);
    Ok((file, values))
}

fn configured_values(
    prefix: &str,
    value: &toml::Value,
    output: &mut std::collections::BTreeMap<String, String>,
) {
    let normalized = prefix.strip_prefix("TELEMETRY_").unwrap_or(prefix);
    let key = format!("FGBUDGET_{normalized}");
    if crate::known::VARIABLES.contains(&key.as_str()) {
        let text = match value {
            toml::Value::String(text) => text.clone(),
            toml::Value::Array(items) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| item.to_string())
                })
                .collect::<Vec<_>>()
                .join(","),
            toml::Value::Table(items) => items
                .iter()
                .map(|(key, value)| format!("{key}={}", value.as_str().unwrap_or_default()))
                .collect::<Vec<_>>()
                .join(";"),
            value => value.to_string(),
        };
        output.insert(key, text);
    } else if let toml::Value::Table(table) = value {
        for (key, value) in table {
            let next = if prefix.is_empty() {
                key.to_uppercase()
            } else {
                format!("{prefix}_{}", key.to_uppercase())
            };
            configured_values(&next, value, output);
        }
    }
}
