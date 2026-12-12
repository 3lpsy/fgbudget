use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use crate::budgets::{ensure_default_budget, parse_timezone};
use crate::env::Env;
use crate::file::read_with_values;
use crate::known::VARIABLES;
use crate::report::{Report, Source};
use crate::retired::retired;
use crate::urls::{ensure_header_name, ensure_public_url};
use crate::version::ensure_actual_version;
use crate::{
    Config, ConfigError, Overrides, api, assistant, auth, bridge, http, locale, log, mcp, notices,
    openid, proposals, recurring, rum, storage, tracing, views,
};

/// Upstream's default port, so a client set up for a local Actual server finds this one.
const DEFAULT_LISTEN: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 5006);
const DEFAULT_DATA_DIR: &str = "data";
/// The upstream release the protocol surface was read from.
const DEFAULT_ACTUAL_VERSION: &str = "26.10.0";

// An injected environment lookup keeps config tests independent of process globals.
pub fn load(
    args: Overrides,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<Config, ConfigError> {
    load_with_report(args, lookup).map(|(config, _)| config)
}

/// `load`, with every resolved setting and where its value came from: what `config check`
/// prints. The settings are judged exactly as `load` judges them, because this is `load`.
pub fn load_with_report(
    args: Overrides,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<(Config, Report), ConfigError> {
    let saved = crate::saved::read_for(&args, &lookup)?;
    resolve(args, &lookup, &saved.settings, false)
}

pub(crate) fn resolve(
    args: Overrides,
    lookup: &dyn Fn(&str) -> Option<String>,
    saved: &std::collections::BTreeMap<String, String>,
    validate_saved: bool,
) -> Result<(Config, Report), ConfigError> {
    let env = Env::new(lookup)
        .with_saved(saved)
        .with_saved_first(validate_saved);
    let (mut file, configured) = read_with_values(args.config.as_deref(), &env)?;

    let listen = env.choose_or(args.listen, "FGBUDGET_LISTEN", file.listen, DEFAULT_LISTEN)?;

    let data_dir = env.choose_or(
        args.data_dir.clone(),
        "FGBUDGET_DATA_DIR",
        file.data_dir.take(),
        PathBuf::from(DEFAULT_DATA_DIR),
    )?;
    ensure_path("data_dir", Some(&data_dir))?;

    let ui_dir = env.choose(args.ui_dir.clone(), "FGBUDGET_UI_DIR", file.ui_dir.take())?;
    ensure_path("ui_dir", ui_dir.as_ref())?;

    let actual_version = env.choose_or(
        args.actual_version.clone(),
        "FGBUDGET_ACTUAL_VERSION",
        file.actual_version.take(),
        DEFAULT_ACTUAL_VERSION.to_owned(),
    )?;
    ensure_actual_version(&actual_version)?;

    let public_url = env
        .choose(
            args.public_url.clone(),
            "FGBUDGET_PUBLIC_URL",
            file.public_url.take(),
        )?
        .map(|url| ensure_public_url(&url))
        .transpose()?;

    let client_address_header = env.choose(
        args.client_address_header.clone(),
        "FGBUDGET_CLIENT_ADDRESS_HEADER",
        file.client_address_header.take(),
    )?;
    if let Some(header) = &client_address_header {
        ensure_header_name(header)?;
    }

    let default_budget = env.choose(
        args.default_budget.clone(),
        "FGBUDGET_DEFAULT_BUDGET",
        file.default_budget.take(),
    )?;
    if let Some(id) = &default_budget {
        ensure_default_budget(id)?;
    }
    let timezone = env
        .choose(
            args.timezone.clone(),
            "FGBUDGET_TIMEZONE",
            file.timezone.take(),
        )?
        .map_or(Ok(chrono_tz::UTC), |zone| parse_timezone(&zone))?;
    let declared_dir = env.choose(
        args.declared_dir.clone(),
        "FGBUDGET_DECLARED_DIR",
        file.declared_dir.take(),
    )?;
    ensure_path("declared_dir", declared_dir.as_ref())?;
    let declared_amounts_file = env.choose(
        args.declared_amounts_file.clone(),
        "FGBUDGET_DECLARED_AMOUNTS_FILE",
        file.declared_amounts_file.take(),
    )?;
    ensure_path("declared_amounts_file", declared_amounts_file.as_ref())?;
    // Amounts name the categories of declared budgets; alone they mean nothing.
    if declared_amounts_file.is_some() && declared_dir.is_none() {
        return Err(ConfigError::new("declared_amounts_file needs declared_dir"));
    }
    let declared_people_file = env.choose(
        args.declared_people_file.clone(),
        "FGBUDGET_DECLARED_PEOPLE_FILE",
        file.declared_people_file.take(),
    )?;
    ensure_path("declared_people_file", declared_people_file.as_ref())?;
    // People belong to declared budgets, as amounts do.
    if declared_people_file.is_some() && declared_dir.is_none() {
        return Err(ConfigError::new("declared_people_file needs declared_dir"));
    }

    if let Some(value) = saved.get("dev_mode") {
        file.dev_mode = Some(
            value
                .parse()
                .map_err(|_| ConfigError::new("dev_mode must be true or false"))?,
        );
    }
    let dev_source = match file.dev_mode {
        Some(_) if saved.contains_key("dev_mode") => Source::Saved,
        Some(_) => Source::File,
        None => Source::Default,
    };
    let dev_mode = file.dev_mode.unwrap_or(false);
    env.note("dev_mode", Some(&dev_mode), dev_source);
    // A development server hands out keys from its command line; keep it off the network.
    if dev_mode && !listen.ip().is_loopback() {
        return Err(ConfigError::new("dev_mode needs a loopback listen address"));
    }
    let bridge = bridge::resolve(file.take_bridge(), &env)?;
    let retired = retired(&file.receipts, &env)?;
    let config = Config {
        bridge,
        listen,
        dev_mode,
        default_budget,
        timezone,
        declared_dir,
        declared_amounts_file,
        declared_people_file,
        data_dir,
        actual_version,
        ui_dir,
        openid: openid::resolve(&args, file.openid, &env, public_url.is_some())?,
        public_url,
        client_address_header,
        auth: auth::resolve(&args, file.auth, &env)?,
        log: log::resolve(&args, file.log, &env)?,
        notices: notices::resolve(&args.observe, file.notices, &env)?,
        api: api::resolve(file.api, &env)?,
        http: http::resolve(file.http, &env)?,
        storage: storage::resolve(file.storage, &env)?,
        tracing: tracing::resolve(&args.observe, file.telemetry.tracing, &env)?,
        rum: rum::resolve(&args.observe, file.ui.rum, &env)?,
        locale: locale::resolve(file.locale, &env)?,
        views: views::resolve(file.views, &env)?,
        proposals: proposals::resolve(file.proposals, &env)?,
        activity_log: proposals::resolve_activity_log(file.activity_log, &env)?,
        recurring: recurring::resolve(file.recurring, &env)?,
        retired: retired
            .iter()
            .map(|(key, ..)| format!("receipts.{key}"))
            .collect(),
        assistant: assistant::resolve(file.assistant, &env)?,
        mcp: mcp::resolve(file.mcp, &env)?,
    };
    if config.mcp.oauth.is_some() && config.openid.is_none() {
        return Err(ConfigError::new("MCP OAuth needs the OpenID issuer"));
    }
    ensure_model_fits_route(&config)?;
    assistant::ensure_fits_route(config.assistant.as_ref(), &config.http)?;
    let is_set = |name: &&str| env.get(name).is_some();
    let unread: Vec<(&str, Source, String)> = VARIABLES
        .iter()
        .copied()
        .filter(is_set)
        .map(|key| (key, env.source(key), env.get(key).unwrap_or_default()))
        .collect();
    let mut report = env.into_report();
    for (_, variable, source) in retired {
        report.record_retired(variable, source);
    }
    for (name, source, value) in unread {
        report.record_unread(name, source, &value);
    }
    for (key, value) in configured {
        report.record_inactive(&key, &value);
    }
    Ok((config, report))
}

/// The suggestion routes wait on the model under the long deadline: a single model request
/// allowed longer would be cut off by the router before its own "too slow" answer. Resends
/// are not counted; each is bounded alone and the route's deadline bounds them together.
fn ensure_model_fits_route(config: &Config) -> Result<(), ConfigError> {
    let route = config.http.long_request_timeout_secs;
    // A pasted message, or one read again, waits on the mail model under the same deadline.
    if let Some(mail_ai) = &config.bridge.mail_ai {
        let model = mail_ai.endpoint.request_timeout_secs;
        if model > route {
            return Err(ConfigError::new(format!(
                "FGBUDGET_MAIL_AI_REQUEST_TIMEOUT_SECS (mail_ai.request_timeout_secs, {model}) is \
                 above FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS (http.long_request_timeout_secs, \
                 {route}): lower the first or raise the second"
            )));
        }
    }
    let Some(categorizer) = &config.bridge.categorizer else {
        return Ok(());
    };
    let model = categorizer.endpoint.request_timeout_secs;
    if model > route {
        return Err(ConfigError::new(format!(
            "FGBUDGET_CATEGORIZER_REQUEST_TIMEOUT_SECS (categorizer.request_timeout_secs, \
             {model}) is above FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS \
             (http.long_request_timeout_secs, {route}): lower the first or raise the second"
        )));
    }
    Ok(())
}

fn ensure_path(key: &str, path: Option<&PathBuf>) -> Result<(), ConfigError> {
    if path.is_some_and(|path| path.as_os_str().is_empty()) {
        return Err(ConfigError::new(format!("{key} must not be empty")));
    }
    Ok(())
}
