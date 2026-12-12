//! The files the settings point at, for `config check --files`: each is opened as `serve`
//! would open it, and a problem is told by the setting's name alone.

use std::path::Path;

use crate::bridge::ModelEndpoint;
use crate::{Config, ConfigError, read_secret_file};

const MAX_CA_BYTES: u64 = 1024 * 1024;

/// What a configured file must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// One line: the secret.
    Secret,
    /// PEM certificates.
    Authorities,
    /// Readable text: its own reader checks the rest.
    Text,
}

type Named<'a> = (&'static str, Option<&'a Path>, Kind);

fn of_model<'a>(key: &'static str, ca: &'static str, model: &'a ModelEndpoint) -> [Named<'a>; 2] {
    [
        (key, model.api_key_file.as_deref(), Kind::Secret),
        (ca, model.ca_file.as_deref(), Kind::Authorities),
    ]
}

/// Every secret and CA file the configuration names, set or not, by its setting.
fn named(config: &Config) -> Vec<Named<'_>> {
    let bridge = &config.bridge;
    let (bank, tracing) = (&bridge.bank_sync, &config.tracing);
    let mut files: Vec<Named<'_>> = vec![
        ("bank_sync.key_file", bank.key_file.as_deref(), Kind::Secret),
        (
            "bank_sync.simplefin_setup_token_file",
            bank.simplefin_setup_token_file.as_deref(),
            Kind::Secret,
        ),
        (
            "simplefin.ca_file",
            bridge.simplefin.ca_file.as_deref(),
            Kind::Authorities,
        ),
        (
            "tracing.headers_file",
            tracing.headers_file.as_deref(),
            Kind::Text,
        ),
    ];
    if let Some(openid) = &config.openid {
        let secret = Some(openid.client_secret_file.as_path());
        files.push(("openid.client_secret_file", secret, Kind::Secret));
        files.push((
            "openid.ca_file",
            openid.ca_file.as_deref(),
            Kind::Authorities,
        ));
    }
    if let Some(categorizer) = &bridge.categorizer {
        let model = &categorizer.endpoint;
        files.extend(of_model(
            "categorizer.api_key_file",
            "categorizer.ca_file",
            model,
        ));
    }
    if let Some(model) = &bridge.mail_ai {
        files.extend(of_model(
            "mail_ai.api_key_file",
            "mail_ai.ca_file",
            &model.endpoint,
        ));
    }
    if let Some(model) = &config.assistant {
        files.extend(of_model(
            "assistant.api_key_file",
            "assistant.ca_file",
            &model.endpoint,
        ));
    }
    files
}

/// Why one file is unusable, without its path or anything it holds.
fn problem(setting: &'static str, path: &Path, kind: Kind) -> Option<String> {
    if kind == Kind::Secret {
        return read_secret_file(setting, path)
            .err()
            .map(|error| error.to_string());
    }
    let Ok(size) = std::fs::metadata(path).map(|found| found.len()) else {
        return Some(format!("could not read {setting}"));
    };
    if size > MAX_CA_BYTES {
        return Some(format!("{setting} is too large"));
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return Some(format!("could not read {setting}"));
    };
    let is_pem = text.contains("-----BEGIN CERTIFICATE-----");
    (kind == Kind::Authorities && !is_pem).then(|| format!("{setting} holds no PEM certificate"))
}

/// Opens every configured secret and CA file. The error is one line per unusable file,
/// naming its setting. No path and no content is repeated.
pub fn check_files(config: &Config) -> Result<(), ConfigError> {
    let problems: Vec<String> = named(config)
        .into_iter()
        .filter_map(|(setting, path, kind)| problem(setting, path?, kind))
        .collect();
    if problems.is_empty() {
        return Ok(());
    }
    Err(ConfigError::new(problems.join("\n")))
}
