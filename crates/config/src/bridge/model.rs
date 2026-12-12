use std::path::PathBuf;

use url::Url;

use crate::{ConfigError, is_https_or_loopback};

/// An OpenAI-compatible chat completions endpoint and the model asked there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEndpoint {
    /// HTTPS, or HTTP on loopback, without credentials.
    pub base_url: String,
    pub model: String,
    /// A file holding the endpoint's bearer key on one line. Unset: no key is sent.
    pub api_key_file: Option<PathBuf>,
    pub request_timeout_secs: u64,
    /// How long connecting may take, within the request's own timeout.
    pub connect_timeout_secs: u64,
    /// A PEM file of the only authorities trusted to sign the endpoint's certificate.
    pub ca_file: Option<PathBuf>,
}

/// A model endpoint's URL, checked. `key` names the setting in the error.
pub(crate) fn ensure_endpoint(key: &str, value: &str) -> Result<String, ConfigError> {
    let refusal = || {
        ConfigError::new(format!(
            "{key} must be an https URL (http only on loopback) without credentials"
        ))
    };
    let url = Url::parse(value).map_err(|_| refusal())?;
    let is_usable = is_https_or_loopback(&url)
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    if !is_usable {
        return Err(refusal());
    }
    Ok(value.to_owned())
}
