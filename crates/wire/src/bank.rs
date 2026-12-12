use std::fmt;

use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::SyncState;
use crate::validate::{validate_bank_name, validate_id, validate_setup_token};

/// One institution a connection reaches, with how many of its linked accounts are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankInstitutionData {
    pub name: String,
    pub domain: Option<String>,
    pub account_count: u32,
}

/// How fresh the bridge's data for one linked account was at the last sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankFeedData {
    /// The budget account.
    pub account_id: String,
    /// The bridge's date for the bank's balance, in Unix seconds; null until a sync read one.
    pub bank_data_at: Option<i64>,
    /// When a sync last added or changed a transaction of the account, in Unix seconds.
    pub last_change_at: Option<i64>,
    /// The bridge's data was older than the server's `stale_days`: the bank's feed is behind.
    pub behind: bool,
}

/// One link to the sync provider; it may feed several accounts, at more than one bank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankConnectionData {
    pub id: String,
    /// The connection's name: the names of `institutions`, or a neutral one while it has none.
    pub institution: String,
    /// The institutions of the linked accounts, by name.
    #[serde(default)]
    pub institutions: Vec<BankInstitutionData>,
    pub state: SyncState,
    pub last_sync_at: Option<i64>,
    pub message: Option<String>,
    pub account_ids: Vec<String>,
    /// One per linked account, in `account_ids`' order.
    #[serde(default)]
    pub feeds: Vec<BankFeedData>,
    /// Requests to the bridge in the last 24 hours, of `requests_limit` a day.
    #[serde(default)]
    pub requests_used: u32,
    #[serde(default)]
    pub requests_limit: u32,
    /// When the oldest of those leaves the 24 hours, in Unix seconds; null while none counts.
    #[serde(default)]
    pub request_frees_at: Option<i64>,
}

impl ResponsableData for BankConnectionData {}

/// A budget's connections. `enabled` is false on a server without bank sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankConnectionsData {
    pub enabled: bool,
    pub connections: Vec<BankConnectionData>,
}

impl ResponsableData for BankConnectionsData {}

/// A SimpleFIN setup token. It is a credential until claimed, so it never prints.
#[derive(Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankTokenData {
    #[validate(custom(function = "validate_setup_token"))]
    pub setup_token: String,
}

impl fmt::Debug for BankTokenData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BankTokenData { setup_token: [redacted] }")
    }
}

/// One account the bank offers, with the budget account it feeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccountData {
    pub external_id: String,
    pub name: String,
    /// The name of the bank or card issuer this account belongs to.
    pub institution: Option<String>,
    #[serde(default)]
    pub institution_domain: Option<String>,
    pub currency: String,
    /// The bank's own figure, in minor units.
    pub balance: Option<i64>,
    pub account_id: Option<String>,
    /// `YYYY-MM-DD`: nothing dated before it is imported.
    pub sync_start: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccountsData {
    pub enabled: bool,
    pub accounts: Vec<ProviderAccountData>,
    /// The connection used its day of requests to the bridge, which was not asked:
    /// `accounts` is empty and `retry_after_secs` says when to ask again.
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub retry_after_secs: Option<u32>,
}

impl ResponsableData for ProviderAccountsData {}

/// One page of the accounts a bank offers: the cursor page's `items` and `next`, with what
/// an empty page means beside them (bank sync off, or the connection out of requests).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccountsPageData {
    pub enabled: bool,
    pub waiting: bool,
    pub retry_after_secs: Option<u32>,
    pub items: Vec<ProviderAccountData>,
    pub next: Option<String>,
}

impl ResponsableData for ProviderAccountsPageData {}

/// Which budget account one of the bank's accounts feeds, and from which day.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankLinkPutData {
    #[validate(custom(function = "validate_id"))]
    pub account_id: String,
    #[validate(custom(function = "validate_bank_name"))]
    pub external_name: String,
    /// `YYYY-MM-DD`. Left out: the server's `first_sync_days` before today.
    #[serde(default)]
    pub sync_start: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRequestState {
    Started,
    /// A run is under way and does the same work.
    Running,
    /// Every connection was asked too recently or used its day of requests to the bridge;
    /// `retry_after_secs` says when to ask again.
    Waiting,
}

/// What "sync now" did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRequestData {
    pub state: SyncRequestState,
    pub retry_after_secs: Option<u32>,
}

impl ResponsableData for SyncRequestData {}
