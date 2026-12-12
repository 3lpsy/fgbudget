use std::path::PathBuf;

use serde::Deserialize;

use crate::env::Env;
use crate::{ConfigError, ObserveOverrides};

const DEFAULT_SAMPLE_RATE: f64 = 0.1;
const DEFAULT_SERVICE_NAME: &str = "fgbudget";
const DEFAULT_ENVIRONMENT: &str = "production";
const ENDPOINT_RULE: &str = "telemetry.tracing.endpoint must be a credential-free HTTPS URL";

/// The `[telemetry]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TelemetryFile {
    pub tracing: TracingFile,
}

/// The `[telemetry.tracing]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct TracingFile {
    pub enabled: Option<bool>,
    pub endpoint: Option<String>,
    pub headers_file: Option<PathBuf>,
    pub sample_rate: Option<f64>,
    pub service_name: Option<String>,
    pub environment: Option<String>,
}

/// Export of traces to an OTLP/HTTP collector. Off by default; the endpoint's credentials
/// live in `headers_file`, never here.
#[derive(Debug, Clone, PartialEq)]
pub struct TracingSettings {
    pub enabled: bool,
    /// The collector's complete traces URL, such as `https://collector.example.com/v1/traces`.
    pub endpoint: String,
    /// A private JSON object of the headers each export carries.
    pub headers_file: Option<PathBuf>,
    /// The share of traces kept, from 0 to 1.
    pub sample_rate: f64,
    pub service_name: String,
    pub environment: String,
}

// `validate` refuses a rate that is not finite, so equality is total on what `load` returns.
impl Eq for TracingSettings {}

impl Default for TracingSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: String::new(),
            headers_file: None,
            sample_rate: DEFAULT_SAMPLE_RATE,
            service_name: DEFAULT_SERVICE_NAME.into(),
            environment: DEFAULT_ENVIRONMENT.into(),
        }
    }
}

fn is_identifier(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

impl TracingSettings {
    /// Checks the settings an enabled exporter needs. Disabled, nothing is read or judged.
    pub fn validate(&self) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        let endpoint = url::Url::parse(&self.endpoint).map_err(|_| ENDPOINT_RULE)?;
        if endpoint.scheme() != "https"
            || endpoint.host_str().is_none()
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || self.endpoint.chars().any(char::is_whitespace)
        {
            return Err(ENDPOINT_RULE.into());
        }
        if !self.sample_rate.is_finite() || !(0.0..=1.0).contains(&self.sample_rate) {
            return Err("telemetry.tracing.sample_rate must be a finite ratio from 0 to 1".into());
        }
        for (field, value) in [
            ("service_name", &self.service_name),
            ("environment", &self.environment),
        ] {
            if !is_identifier(value) {
                return Err(format!(
                    "telemetry.tracing.{field} must be a bounded identifier"
                ));
            }
        }
        Ok(())
    }

    /// The startup line. It names neither the endpoint nor a header.
    pub fn describe(&self) -> String {
        if self.enabled {
            format!(
                "on, service {}, environment {}",
                self.service_name, self.environment
            )
        } else {
            "off".to_owned()
        }
    }
}

pub(crate) fn resolve(
    args: &ObserveOverrides,
    file: TracingFile,
    env: &Env,
) -> Result<TracingSettings, ConfigError> {
    let defaults = TracingSettings::default();
    let settings = TracingSettings {
        enabled: env.choose_or(
            args.tracing_enabled,
            "FGBUDGET_TRACING_ENABLED",
            file.enabled,
            false,
        )?,
        endpoint: env
            .choose(
                args.tracing_endpoint.clone(),
                "FGBUDGET_TRACING_ENDPOINT",
                file.endpoint,
            )?
            .unwrap_or_default(),
        headers_file: env.choose(
            args.tracing_headers_file.clone(),
            "FGBUDGET_TRACING_HEADERS_FILE",
            file.headers_file,
        )?,
        sample_rate: env.choose_or(
            args.tracing_sample_rate,
            "FGBUDGET_TRACING_SAMPLE_RATE",
            file.sample_rate,
            defaults.sample_rate,
        )?,
        service_name: env.choose_or(
            args.tracing_service_name.clone(),
            "FGBUDGET_TRACING_SERVICE_NAME",
            file.service_name,
            defaults.service_name,
        )?,
        environment: env.choose_or(
            args.tracing_environment.clone(),
            "FGBUDGET_TRACING_ENVIRONMENT",
            file.environment,
            defaults.environment,
        )?,
    };
    settings.validate().map_err(ConfigError::new)?;
    Ok(settings)
}
