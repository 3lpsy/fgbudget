use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// `GET /api/v1/rum-config`: what a signed-in page starts browser monitoring with, `rum` null
/// while monitoring is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumConfigData {
    pub rum: Option<UiRum>,
}

impl ResponsableData for RumConfigData {}

/// What the page's loader starts the monitoring SDK with. `site` empty means the page's own
/// origin; `client_token` is public to every signed-in viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiRum {
    pub site: String,
    pub organization: String,
    pub client_token: String,
    pub service: String,
    pub env: String,
    pub version: String,
    pub session_sample_rate: u8,
    /// The server exports traces, so first-party API calls may carry a `traceparent`.
    #[serde(default)]
    pub tracing_enabled: bool,
    /// The commit the server was built from, when the build named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_revision: Option<String>,
}
