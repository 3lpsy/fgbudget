use std::path::PathBuf;

use serde::Deserialize;

use crate::env::Env;
use crate::urls::ensure_issuer;
use crate::{ConfigError, Overrides};

const MAX_CLIENT_ID_CHARS: usize = 255;

/// The `[openid]` settings: the one provider people sign in with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenId {
    /// The issuer, or its discovery document's own URL.
    pub issuer: String,
    pub client_id: String,
    /// A file holding the client secret, read once at startup.
    pub client_secret_file: PathBuf,
    /// A PEM file of the only authorities trusted to sign the provider's certificate.
    pub ca_file: Option<PathBuf>,
    /// How long connecting to the provider may take.
    pub connect_timeout_secs: u64,
    /// How long one request to the provider may take; upstream gives it 20 seconds.
    pub request_timeout_secs: u64,
}

/// The `[openid]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OpenIdFile {
    pub issuer: Option<String>,
    pub client_id: Option<String>,
    pub client_secret_file: Option<PathBuf>,
    pub ca_file: Option<PathBuf>,
    pub connect_timeout_secs: Option<u64>,
    pub request_timeout_secs: Option<u64>,
}

/// `None` when no key is set. One key set means the provider is wanted, so the rest must be too.
pub(crate) fn resolve(
    args: &Overrides,
    file: OpenIdFile,
    env: &Env,
    has_public_url: bool,
) -> Result<Option<OpenId>, ConfigError> {
    let issuer = env.choose(
        args.openid_issuer.clone(),
        "FGBUDGET_OPENID_ISSUER",
        file.issuer,
    )?;
    let client_id = env.choose(
        args.openid_client_id.clone(),
        "FGBUDGET_OPENID_CLIENT_ID",
        file.client_id,
    )?;
    let client_secret_file = env.choose(
        args.openid_client_secret_file.clone(),
        "FGBUDGET_OPENID_CLIENT_SECRET_FILE",
        file.client_secret_file,
    )?;
    let ca_file = env.choose(
        args.openid_ca_file.clone(),
        "FGBUDGET_OPENID_CA_FILE",
        file.ca_file,
    )?;
    let connect_timeout_secs = env.number(
        "FGBUDGET_OPENID_CONNECT_TIMEOUT_SECS",
        file.connect_timeout_secs,
        10,
        1..=120,
    )?;
    let request_timeout_secs = env.number(
        "FGBUDGET_OPENID_REQUEST_TIMEOUT_SECS",
        file.request_timeout_secs,
        20,
        1..=600,
    )?;
    let (issuer, client_id, client_secret_file) = match (issuer, client_id, client_secret_file) {
        (None, None, None) if ca_file.is_none() => return Ok(None),
        (Some(issuer), Some(client_id), Some(secret)) => (issuer, client_id, secret),
        _ => {
            return Err(ConfigError::new(
                "openid needs issuer, client_id and client_secret_file together",
            ));
        }
    };
    if !has_public_url {
        return Err(ConfigError::new("openid needs public_url"));
    }
    let is_client_id = (1..=MAX_CLIENT_ID_CHARS).contains(&client_id.chars().count())
        && !client_id.chars().any(char::is_control);
    if !is_client_id {
        return Err(ConfigError::new(
            "openid.client_id must be 1 to 255 characters without control characters",
        ));
    }
    let is_empty = |path: &PathBuf| path.as_os_str().is_empty();
    if is_empty(&client_secret_file) || ca_file.as_ref().is_some_and(is_empty) {
        return Err(ConfigError::new(
            "openid.client_secret_file and openid.ca_file must not be empty",
        ));
    }
    Ok(Some(OpenId {
        issuer: ensure_issuer(&issuer)?,
        client_id,
        client_secret_file,
        ca_file,
        connect_timeout_secs,
        request_timeout_secs,
    }))
}
