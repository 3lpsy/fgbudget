use std::path::Path;
use std::time::Duration;

use fgbudget_tls_trust::{CaFile, client_config};
use reqwest::redirect::Policy;

use crate::WorkerError;

/// How long one destination's client waits: to connect, and for a whole request.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timeouts {
    pub connect: Duration,
    /// A ceiling above the per-request timeout each call sets itself.
    pub total: Duration,
}

impl Timeouts {
    /// `request_secs` is the destination's own per-request setting; the client's ceiling is
    /// twice that, so the call's timeout is the one that fires.
    pub(crate) fn from_secs(connect_secs: u64, request_secs: u64) -> Self {
        Self {
            connect: Duration::from_secs(connect_secs),
            total: Duration::from_secs(request_secs).saturating_mul(2),
        }
    }
}

/// One outbound HTTP client, built once per destination and reused, so connections are. It
/// follows no redirect, since one could carry a credential to another host (the SimpleFIN
/// client follows the bridge's by its own rule), and no proxy setting of the environment is used. With `tls` the trust roots are the CA file's
/// alone, or the system's when none is set.
pub(crate) fn client(
    setting: &'static str,
    tls: bool,
    ca_file: Option<&Path>,
    timeouts: Timeouts,
) -> Result<reqwest::Client, WorkerError> {
    let mut http = reqwest::Client::builder()
        .redirect(Policy::none())
        .connect_timeout(timeouts.connect)
        .timeout(timeouts.total)
        .no_proxy();
    if tls {
        let ca = ca_file.map(|path| CaFile { setting, path });
        let config = client_config(ca).map_err(|error| WorkerError::setup(setting, error))?;
        http = http.use_preconfigured_tls(config);
    }
    http.build()
        .map_err(|error| WorkerError::setup(setting, error.without_url()))
}

/// Whether a configured URL is reached over TLS. A loopback model server may be plain HTTP.
pub(crate) fn is_https(url: &str) -> bool {
    url.trim_start().to_ascii_lowercase().starts_with("https:")
}
