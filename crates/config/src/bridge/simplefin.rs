use std::path::PathBuf;

use serde::Deserialize;

use super::paths::path;
use crate::ConfigError;
use crate::env::Env;

/// The `[simplefin]` settings: bounds on the client of the SimpleFIN bridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimplefinConfig {
    pub request_timeout_secs: u64,
    /// How long connecting to the bridge may take, within the request's own timeout.
    pub connect_timeout_secs: u64,
    /// How long the bridge is given to list a connection's accounts for the linking screen.
    pub accounts_timeout_secs: u64,
    /// The longest span one request covers; the bridge allows 90 days.
    pub max_range_days: u32,
    /// The most requests one sync splits into.
    pub max_windows: u32,
    /// The most requests one connection sends the bridge in any 24 hours; it allows about 24.
    pub max_daily_requests: u32,
    pub max_body_bytes: usize,
    /// The most redirects of the bridge one request follows; 0 follows none.
    pub max_redirects: u32,
    /// Whether a redirect may go to another https host of the bridge's own parent domain.
    pub redirect_sibling_hosts: bool,
    /// 1 or 2. Unset: 2, which the bridge's guide asks for.
    pub protocol_version: Option<u8>,
    /// A PEM file of the only authorities trusted to sign the bridge's certificate.
    pub ca_file: Option<PathBuf>,
}

/// The `[simplefin]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct SimplefinFile {
    pub request_timeout_secs: Option<u64>,
    pub connect_timeout_secs: Option<u64>,
    pub accounts_timeout_secs: Option<u64>,
    pub max_range_days: Option<u32>,
    pub max_windows: Option<u32>,
    pub max_daily_requests: Option<u32>,
    pub max_body_bytes: Option<usize>,
    pub max_redirects: Option<u32>,
    pub redirect_sibling_hosts: Option<bool>,
    pub protocol_version: Option<u8>,
    pub ca_file: Option<PathBuf>,
}

pub(crate) fn resolve(file: SimplefinFile, env: &Env) -> Result<SimplefinConfig, ConfigError> {
    let version = env.optional("FGBUDGET_SIMPLEFIN_PROTOCOL_VERSION", file.protocol_version)?;
    if version.is_some_and(|version| !(1..=2).contains(&version)) {
        return Err(ConfigError::new(
            "FGBUDGET_SIMPLEFIN_PROTOCOL_VERSION must be 1 or 2",
        ));
    }
    let max_windows = env.number(
        "FGBUDGET_SIMPLEFIN_MAX_WINDOWS",
        file.max_windows,
        8,
        1..=24,
    )?;
    let max_daily_requests = env.number(
        "FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS",
        file.max_daily_requests,
        20,
        1..=24,
    )?;
    // A sync is counted whole before it is sent, so its windows must fit in one day.
    if max_daily_requests < max_windows {
        return Err(ConfigError::new(
            "FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS is below FGBUDGET_SIMPLEFIN_MAX_WINDOWS",
        ));
    }
    Ok(SimplefinConfig {
        request_timeout_secs: env.number(
            "FGBUDGET_SIMPLEFIN_REQUEST_TIMEOUT_SECS",
            file.request_timeout_secs,
            60,
            1..=600,
        )?,
        connect_timeout_secs: env.number(
            "FGBUDGET_SIMPLEFIN_CONNECT_TIMEOUT_SECS",
            file.connect_timeout_secs,
            10,
            1..=120,
        )?,
        accounts_timeout_secs: env.number(
            "FGBUDGET_SIMPLEFIN_ACCOUNTS_TIMEOUT_SECS",
            file.accounts_timeout_secs,
            15,
            1..=60,
        )?,
        max_range_days: env.number(
            "FGBUDGET_SIMPLEFIN_MAX_RANGE_DAYS",
            file.max_range_days,
            90,
            1..=366,
        )?,
        max_windows,
        max_daily_requests,
        max_body_bytes: env.number(
            "FGBUDGET_SIMPLEFIN_MAX_BODY_BYTES",
            file.max_body_bytes,
            16 * 1024 * 1024,
            1024..=256 * 1024 * 1024,
        )?,
        max_redirects: env.number(
            "FGBUDGET_SIMPLEFIN_MAX_REDIRECTS",
            file.max_redirects,
            3,
            0..=5,
        )?,
        redirect_sibling_hosts: env.setting(
            "FGBUDGET_SIMPLEFIN_REDIRECT_SIBLING_HOSTS",
            file.redirect_sibling_hosts,
            true,
        )?,
        protocol_version: version,
        ca_file: path(env, "FGBUDGET_SIMPLEFIN_CA_FILE", file.ca_file)?,
    })
}
