use serde::Deserialize;

use crate::env::Env;
use crate::{ConfigError, ObserveOverrides};

const DEFAULT_SERVICE: &str = "fgbudget";
const DEFAULT_ENV: &str = "production";
const DEFAULT_SESSION_SAMPLE_RATE: u8 = 100;
const NAME_RULE: &str = "must be 1-64 of a-z, 0-9, ., _ and -, starting alphanumeric";

/// The `[ui]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct UiFile {
    pub rum: RumFile,
}

/// The `[ui.rum]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RumFile {
    pub enabled: Option<bool>,
    pub organization: Option<String>,
    pub client_token: Option<String>,
    pub site: Option<String>,
    pub service: Option<String>,
    pub env: Option<String>,
    pub session_sample_rate: Option<u8>,
}

/// Browser monitoring of the web UI. `client_token` is public to every signed-in viewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rum {
    /// The ingest host with an optional port. Empty: the page's own origin, relayed by the front.
    pub site: String,
    pub organization: String,
    pub client_token: String,
    pub service: String,
    pub env: String,
    pub session_sample_rate: u8,
}

impl Rum {
    /// The origin the page's `connect-src` must add: none while the page posts to its own origin.
    pub fn connect_origin(&self) -> Option<String> {
        (!self.site.is_empty()).then(|| format!("https://{}", self.site))
    }

    /// The startup line. It never names the token.
    pub fn describe(rum: Option<&Self>) -> String {
        match rum {
            None => "off".to_owned(),
            Some(rum) => {
                let site = if rum.site.is_empty() {
                    "self"
                } else {
                    &rum.site
                };
                format!("on, site {site}, organization {}", rum.organization)
            }
        }
    }
}

/// Off unless `enabled` is true; the other keys are then read and each must have its shape.
pub(crate) fn resolve(
    args: &ObserveOverrides,
    file: RumFile,
    env: &Env,
) -> Result<Option<Rum>, ConfigError> {
    let is_enabled = env.choose_or(
        args.ui_rum_enabled,
        "FGBUDGET_UI_RUM_ENABLED",
        file.enabled,
        false,
    )?;
    if !is_enabled {
        return Ok(None);
    }
    let organization = env
        .choose(
            args.ui_rum_organization.clone(),
            "FGBUDGET_UI_RUM_ORGANIZATION",
            file.organization,
        )?
        .unwrap_or_default();
    let client_token = env
        .choose(
            args.ui_rum_client_token.clone(),
            "FGBUDGET_UI_RUM_CLIENT_TOKEN",
            file.client_token,
        )?
        .unwrap_or_default();
    let site = env
        .choose(args.ui_rum_site.clone(), "FGBUDGET_UI_RUM_SITE", file.site)?
        .unwrap_or_default();
    let service = env.choose_or(
        args.ui_rum_service.clone(),
        "FGBUDGET_UI_RUM_SERVICE",
        file.service,
        DEFAULT_SERVICE.to_owned(),
    )?;
    let environment = env.choose_or(
        args.ui_rum_env.clone(),
        "FGBUDGET_UI_RUM_ENV",
        file.env,
        DEFAULT_ENV.to_owned(),
    )?;
    let session_sample_rate = env.choose_or(
        args.ui_rum_session_sample_rate,
        "FGBUDGET_UI_RUM_SESSION_SAMPLE_RATE",
        file.session_sample_rate,
        DEFAULT_SESSION_SAMPLE_RATE,
    )?;

    let refuse = |key: &str, rule: &str| Err(ConfigError::new(format!("ui.rum.{key} {rule}")));
    if !is_token(&organization, 64) {
        return refuse("organization", "must be 1-64 of A-Z, a-z, 0-9, _ and -");
    }
    if !is_token(&client_token, 128) {
        return refuse("client_token", "must be 1-128 of A-Z, a-z, 0-9, _ and -");
    }
    if !site.is_empty() && !is_site(&site) {
        return refuse(
            "site",
            "must be a host with an optional port, without scheme or path",
        );
    }
    if !is_name(&service) {
        return refuse("service", NAME_RULE);
    }
    if !is_name(&environment) {
        return refuse("env", NAME_RULE);
    }
    if session_sample_rate > 100 {
        return refuse("session_sample_rate", "must be an integer from 0 to 100");
    }
    Ok(Some(Rum {
        site,
        organization,
        client_token,
        service,
        env: environment,
        session_sample_rate,
    }))
}

fn is_token(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_name(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 64
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}

/// The page's loader applies the same rule, so a value accepted here starts the SDK there.
fn is_site(value: &str) -> bool {
    let (host, port) = match value.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (value, None),
    };
    let is_port = port.is_none_or(|port| {
        (1..=5).contains(&port.len())
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u32>().is_ok_and(|n| (1..=65535).contains(&n))
    });
    let is_label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    value.len() <= 255 && is_port && host.split('.').all(is_label)
}
