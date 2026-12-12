use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

use crate::{LocaleData, ViewsData};

/// What a person is to one budget: its owner, or someone it was shared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    Owner,
    Member,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberData {
    pub user_id: String,
    pub display_name: String,
    pub role: MemberRole,
    pub is_you: bool,
}

impl ResponsableData for MemberData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AboutData {
    pub version: String,
    /// A development server: the UI may then take a key handed to it in the address.
    pub dev_mode: bool,
    pub features: FeaturesData,
    /// How money and dates read when a budget does not say (`[locale]`).
    #[serde(default)]
    pub locale: LocaleData,
    /// How far the budget months and the reports reach (`[views]`).
    #[serde(default)]
    pub views: ViewsData,
}

impl ResponsableData for AboutData {}

/// Which optional features the server has switched on: the one list of them. Booleans only:
/// this is public.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeaturesData {
    pub worker: bool,
    pub bank_sync: bool,
    pub categorizer: bool,
    pub auto_apply: bool,
    pub receipts: bool,
    pub backups: bool,
    pub tracing: bool,
    pub rum: bool,
    pub proposals: bool,
    pub recurring: bool,
    /// Received mail is matched to transactions or made into them.
    pub mail: bool,
    /// Reference documents give the model context and run jobs that end with proposals.
    pub reference: bool,
    /// The chat that reads a budget and proposes changes.
    pub assistant: bool,
    /// MCP clients may read budgets at `/mcp` and suggest changes as proposals.
    pub mcp: bool,
}

/// Where receipts are forwarded and what came of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptInboxData {
    pub enabled: bool,
    pub address: Option<String>,
    pub received_count: u32,
    pub waiting_count: u32,
    pub last_received_at: Option<i64>,
}

impl ResponsableData for ReceiptInboxData {}

/// How categories are suggested, for the settings page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorizerData {
    pub enabled: bool,
    pub model: Option<String>,
    pub sure_confidence: u8,
    pub auto_apply: bool,
    pub auto_apply_confidence: u8,
}

impl ResponsableData for CategorizerData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalSettingsData {
    pub enabled: bool,
    pub expire_days: i64,
    pub retention_days: i64,
    pub max_pending: u32,
    pub api_keys_may_approve: bool,
}

impl ResponsableData for ProposalSettingsData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringSettingsData {
    pub enabled: bool,
    pub history_days: u32,
    pub min_occurrences: u32,
    pub date_drift_days: u32,
    pub amount_tolerance_percent: u32,
    pub missed_grace_days: u32,
    pub max_suggestions: u32,
}

impl ResponsableData for RecurringSettingsData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerConfigData {
    pub revision: u64,
    pub entries: Vec<ServerSettingData>,
}
impl ResponsableData for ServerConfigData {}

/// What a setting's value is: what an editor offers for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingKind {
    Switch,
    Integer,
    Decimal,
    #[default]
    Text,
}

/// What a number setting counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingUnit {
    Seconds,
    Milliseconds,
    Days,
    Months,
    Percent,
    Bytes,
    Mebibytes,
    Characters,
}

/// Where a setting's value comes from, lowest precedence first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingSource {
    #[default]
    Default,
    File,
    Saved,
    Env,
    Flag,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerSettingData {
    pub key: String,
    pub kind: SettingKind,
    /// The inclusive range of a number setting, as the server prints it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<SettingUnit>,
    /// False for a setting only the start of the server can choose.
    pub editable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_set: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_set: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_set: Option<bool>,
    pub source: SettingSource,
    pub secret: bool,
    pub pending: bool,
}

impl ServerSettingData {
    /// A saved value would do nothing: the environment or a flag decides, or only the start can.
    pub fn is_locked(&self) -> bool {
        !self.editable || matches!(self.source, SettingSource::Env | SettingSource::Flag)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, validator::Validate)]
#[serde(deny_unknown_fields)]
pub struct ServerConfigInput {
    pub revision: u64,
    #[validate(length(min = 1, max = 256))]
    pub changes: std::collections::BTreeMap<String, Option<String>>,
}
