use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpGrantData {
    pub id: String,
    pub client_id: String,
    pub may_write: bool,
    #[serde(default)]
    pub budget_writes: bool,
    pub created_at: i64,
    pub expires_at: i64,
}

impl ResponsableData for McpGrantData {}

/// The effective server policy. Individual access may be further limited by credentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpPolicyData {
    pub enabled: bool,
    pub endpoint_path: String,
    pub api_keys: bool,
    pub oauth: bool,
    pub consent: bool,
    pub allow_proposals: bool,
    pub allow_writes: bool,
    /// This credential is a first-party session that can inspect and revoke its own grants.
    #[serde(default)]
    pub can_manage_grants: bool,
}

impl ResponsableData for McpPolicyData {}
