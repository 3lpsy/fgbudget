use fgbudget_auth::{CallLimiter, FailureLimiter};
use fgbudget_config::Mcp;

pub const MCP_PATH: &str = "/mcp";

/// The MCP endpoint's settings and its count of calls per key, shared by every request.
pub struct McpGate {
    pub consent: Option<fgbudget_mcp_grants::ConsentServer>,
    pub settings: Mcp,
    pub calls: CallLimiter,
    pub oauth_failures: FailureLimiter,
}

impl McpGate {
    pub fn new(settings: Mcp) -> Self {
        Self {
            consent: None,
            calls: CallLimiter::per_minute(settings.calls_per_minute),
            oauth_failures: FailureLimiter::new(60, 20),
            settings,
        }
    }
}

/// Off, as the settings' default is.
impl Default for McpGate {
    fn default() -> Self {
        Self::new(Mcp::default())
    }
}
