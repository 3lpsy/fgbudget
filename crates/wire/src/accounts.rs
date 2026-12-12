use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::{validate_id, validate_name};

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Checking,
    Savings,
    Credit,
    Investment,
    Loan,
    Cash,
}

impl AccountKind {
    /// The spelling on the wire and in the server's record of an account's kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checking => "checking",
            Self::Savings => "savings",
            Self::Credit => "credit",
            Self::Investment => "investment",
            Self::Loan => "loan",
            Self::Cash => "cash",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let all = [
            Self::Checking,
            Self::Savings,
            Self::Credit,
            Self::Investment,
            Self::Loan,
            Self::Cash,
        ];
        all.into_iter().find(|kind| kind.as_str() == text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    Manual,
    Ok,
    Syncing,
    NeedsReconnect,
    Failed,
}

/// How an account gets its transactions. `manual`: a person enters them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSyncData {
    pub state: SyncState,
    pub connection_id: Option<String>,
    pub last_sync_at: Option<i64>,
    pub message: Option<String>,
    /// The bank's own posted balance at the last sync that read it, in minor units.
    #[serde(default)]
    pub bank_balance: Option<i64>,
    /// Unix seconds of that sync.
    #[serde(default)]
    pub bank_balance_at: Option<i64>,
    /// `bank_balance` minus the account's cleared balance: zero when they agree.
    #[serde(default)]
    pub difference: Option<i64>,
    /// The name of the institution the linked account belongs to, once a sync has read it.
    #[serde(default)]
    pub institution: Option<String>,
}

impl AccountSyncData {
    pub fn manual() -> Self {
        Self {
            state: SyncState::Manual,
            connection_id: None,
            last_sync_at: None,
            message: None,
            bank_balance: None,
            bank_balance_at: None,
            difference: None,
            institution: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountData {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub closed: bool,
    pub balance: i64,
    pub cleared_balance: i64,
    pub uncleared_count: u32,
    pub pending_count: u32,
    /// `YYYY-MM-DD`, in the server's zone.
    pub last_reconciled: Option<String>,
    /// The date of the account's newest transaction.
    pub updated: Option<String>,
    pub sync: AccountSyncData,
}

impl ResponsableData for AccountData {}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountStoreData {
    #[validate(custom(function = "validate_name"))]
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub starting_balance: i64,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconcileStoreData {
    pub statement_balance: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationData {
    pub reconciled_count: u32,
    pub adjustment: i64,
}

impl ResponsableData for ReconciliationData {}

/// What to change of an account; a field left out stays as it is.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountUpdateData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_name"))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<AccountKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_budget: Option<bool>,
}

/// Closing an account: where a balance other than zero goes.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseAccountData {
    #[validate(custom(function = "validate_id"))]
    pub transfer_account_id: Option<String>,
}
