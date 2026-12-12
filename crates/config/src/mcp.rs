use std::{collections::BTreeMap, path::PathBuf};

use url::{Host, Url};

use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[mcp]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct McpFile {
    pub enabled: Option<bool>,
    pub allow_proposals: Option<bool>,
    pub allow_writes: Option<bool>,
    pub calls_per_minute: Option<u32>,
    pub oauth_client_id: Option<String>,
    pub consent_cli_id: Option<String>,
    pub consent_https_clients: Option<String>,
    pub consent_upstream_id: Option<String>,
    pub consent_upstream_secret_file: Option<PathBuf>,
    pub oauth_client_secret_file: Option<PathBuf>,
    pub zitadel_project_id: Option<String>,
}

/// The `[mcp]` settings: the endpoint MCP clients read a budget through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mcp {
    /// Off: `/mcp` answers every authenticated request with 409 `feature-disabled`.
    pub enabled: bool,
    /// Lets a key that writes file proposals over MCP. Direct writes require a separate grant and switch.
    pub allow_proposals: bool,
    /// Permit direct ledger mutations from a user-approved MCP write grant.
    pub allow_writes: bool,
    /// The most calls one key makes in a minute.
    pub calls_per_minute: u32,
    pub oauth: Option<McpOAuth>,
    pub consent: Option<McpConsent>,
}

/// The resource server's confidential client. Public clients register separately with the issuer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpOAuth {
    pub client_id: String,
    pub client_secret_file: PathBuf,
    pub zitadel_project_id: Option<String>,
}

/// Local MCP authorization server and its separate upstream confidential OIDC client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpConsent {
    pub cli_id: String,
    pub https_clients: BTreeMap<String, String>,
    pub upstream_id: String,
    pub upstream_secret_file: PathBuf,
}

impl McpConsent {
    pub fn is_public_client(&self, id: &str) -> bool {
        id == self.cli_id || self.https_clients.contains_key(id)
    }
}

// Each extra client is bound to one exact HTTPS return URL.
fn https_clients(value: &str) -> Result<BTreeMap<String, String>, ConfigError> {
    let invalid = || {
        ConfigError::new("mcp.consent_https_clients requires unique client_id=https_callback pairs")
    };
    let mut clients = BTreeMap::new();
    for entry in value.split_ascii_whitespace() {
        let (id, callback) = entry.split_once('=').ok_or_else(invalid)?;
        let url = Url::parse(callback).map_err(|_| invalid())?;
        if id.is_empty()
            || id.len() > 128
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || url.scheme() != "https"
            || !is_callback_host(url.host())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.as_str() != callback
            || clients.insert(id.to_owned(), callback.to_owned()).is_some()
        {
            return Err(invalid());
        }
    }
    Ok(clients)
}

// A callback origin also appears as a single source in the consent page's browser policy.
fn is_callback_host(host: Option<Host<&str>>) -> bool {
    match host {
        Some(Host::Domain(name)) => name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')),
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => true,
        None => false,
    }
}

impl Default for Mcp {
    fn default() -> Self {
        Self {
            oauth: None,
            consent: None,
            enabled: false,
            allow_proposals: false,
            allow_writes: false,
            calls_per_minute: 120,
        }
    }
}

// Every key is read whether or not the feature is on, so a typo in one is caught either way.
pub(crate) fn resolve(file: McpFile, env: &Env) -> Result<Mcp, ConfigError> {
    let client_id: Option<String> =
        env.optional("FGBUDGET_MCP_OAUTH_CLIENT_ID", file.oauth_client_id)?;
    let secret: Option<PathBuf> = env.optional(
        "FGBUDGET_MCP_OAUTH_CLIENT_SECRET_FILE",
        file.oauth_client_secret_file,
    )?;
    let project: Option<String> =
        env.optional("FGBUDGET_MCP_ZITADEL_PROJECT_ID", file.zitadel_project_id)?;
    if project
        .as_ref()
        .is_some_and(|id| id.is_empty() || id.len() > 64 || !id.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err(ConfigError::new(
            "mcp.zitadel_project_id must be a numeric project ID",
        ));
    }
    let oauth = match (client_id, secret) {
        (Some(id), Some(file))
            if !id.trim().is_empty()
                && id.len() <= 255
                && !id.chars().any(char::is_control)
                && !file.as_os_str().is_empty() =>
        {
            Some(McpOAuth {
                client_id: id,
                client_secret_file: file,
                zitadel_project_id: project,
            })
        }
        (None, None) if project.is_none() => None,
        _ => {
            return Err(ConfigError::new(
                "MCP OAuth needs oauth_client_id and oauth_client_secret_file together",
            ));
        }
    };
    let cli = env.optional("FGBUDGET_MCP_CONSENT_CLI_ID", file.consent_cli_id)?;
    let https_clients = https_clients(&env.setting(
        "FGBUDGET_MCP_CONSENT_HTTPS_CLIENTS",
        file.consent_https_clients,
        String::new(),
    )?)?;
    let upstream = env.optional("FGBUDGET_MCP_CONSENT_UPSTREAM_ID", file.consent_upstream_id)?;
    let upstream_secret = env.optional(
        "FGBUDGET_MCP_CONSENT_UPSTREAM_SECRET_FILE",
        file.consent_upstream_secret_file,
    )?;
    let valid_id =
        |s: &str| !s.is_empty() && s.len() <= 255 && s.bytes().all(|b| b.is_ascii_graphic());
    let consent = match (cli, upstream, upstream_secret) {
        (None, None, None) if https_clients.is_empty() => None,
        (Some(cli_id), Some(upstream_id), Some(upstream_secret_file))
            if valid_id(&cli_id)
                && valid_id(&upstream_id)
                && cli_id != upstream_id
                && !https_clients.contains_key(&cli_id)
                && !https_clients.contains_key(&upstream_id)
                && !upstream_secret_file.as_os_str().is_empty()
                && oauth.as_ref().is_some_and(|o| {
                    o.client_id != cli_id
                        && o.client_id != upstream_id
                        && !https_clients.contains_key(&o.client_id)
                }) =>
        {
            Some(McpConsent {
                cli_id,
                https_clients,
                upstream_id,
                upstream_secret_file,
            })
        }
        _ => {
            return Err(ConfigError::new(
                "MCP consent requires a registered CLI ID, a separate upstream client ID and secret file, and resource introspection",
            ));
        }
    };
    let defaults = Mcp::default();
    Ok(Mcp {
        consent,
        oauth,
        enabled: env.setting("FGBUDGET_MCP_ENABLED", file.enabled, false)?,
        allow_proposals: env.setting(
            "FGBUDGET_MCP_ALLOW_PROPOSALS",
            file.allow_proposals,
            false,
        )?,
        allow_writes: env.setting("FGBUDGET_MCP_ALLOW_WRITES", file.allow_writes, false)?,
        calls_per_minute: env.number(
            "FGBUDGET_MCP_CALLS_PER_MINUTE",
            file.calls_per_minute,
            defaults.calls_per_minute,
            1..=6000,
        )?,
    })
}
