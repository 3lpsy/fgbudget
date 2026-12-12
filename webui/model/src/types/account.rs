use serde::{Deserialize, Serialize};

use super::Id;
use crate::Date;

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
    pub const ALL: [Self; 6] = [
        Self::Checking,
        Self::Savings,
        Self::Credit,
        Self::Investment,
        Self::Loan,
        Self::Cash,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Checking => "Checking",
            Self::Savings => "Savings",
            Self::Credit => "Credit card",
            Self::Investment => "Investment",
            Self::Loan => "Loan",
            Self::Cash => "Cash",
        }
    }
}

/// Where an account's bank link stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    /// No bank link: the balance is what people enter.
    Manual,
    Ok,
    Syncing,
    /// The bank refuses the link until someone signs in there again.
    NeedsReconnect,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSync {
    pub state: SyncState,
    pub connection_id: Option<Id>,
    /// Unix seconds of the last sync that worked.
    pub last_sync_at: Option<i64>,
    /// The bank's or the server's own words for a state that needs someone.
    pub message: Option<String>,
    /// The bank's own posted balance at the last sync that read it, in minor units.
    #[serde(default)]
    pub bank_balance: Option<i64>,
    /// Unix seconds of that sync.
    #[serde(default)]
    pub bank_balance_at: Option<i64>,
    /// `bank_balance` minus `cleared_balance`: zero when the bank and the account agree.
    #[serde(default)]
    pub difference: Option<i64>,
    /// The bank or card issuer the linked account belongs to, once the server has read it.
    #[serde(default)]
    pub institution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub closed: bool,
    pub balance: i64,
    pub cleared_balance: i64,
    pub uncleared_count: u32,
    pub pending_count: u32,
    pub last_reconciled: Option<Date>,
    /// The date of the newest transaction: when a manual account was last touched.
    pub updated: Option<Date>,
    pub sync: AccountSync,
}

impl Account {
    pub fn is_reconnect_needed(&self) -> bool {
        self.sync.state == SyncState::NeedsReconnect
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInput {
    pub name: String,
    pub kind: AccountKind,
    pub on_budget: bool,
    pub starting_balance: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconcileInput {
    /// The balance the bank's statement shows.
    pub statement_balance: i64,
}

/// What a reconcile did: how many transactions it locked and the adjustment it had to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reconciliation {
    pub reconciled_count: u32,
    /// Zero when the cleared balance already matched the statement.
    pub adjustment: i64,
}

/// One institution a connection reaches, with how many of its linked accounts are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankInstitution {
    pub name: String,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub account_count: u32,
}

/// One link to the sync provider; it may reach several institutions and feed several accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankConnection {
    pub id: Id,
    /// The connection's name: its institutions' names, or a neutral one while none is known.
    pub institution: String,
    /// The institutions of the linked accounts, by name.
    #[serde(default)]
    pub institutions: Vec<BankInstitution>,
    pub state: SyncState,
    pub last_sync_at: Option<i64>,
    pub message: Option<String>,
    pub account_ids: Vec<Id>,
    /// Requests to the sync provider in the last 24 hours, of `requests_limit` a day. A limit
    /// of 0 is an older server that does not say.
    #[serde(default)]
    pub requests_used: u32,
    #[serde(default)]
    pub requests_limit: u32,
    /// When the oldest of those leaves the 24 hours, in Unix seconds.
    #[serde(default)]
    pub request_frees_at: Option<i64>,
}

impl BankConnection {
    /// The requests left today, or nothing from a server that does not count them.
    pub fn requests_left(&self) -> Option<u32> {
        let left = self.requests_limit.saturating_sub(self.requests_used);
        (self.requests_limit > 0).then_some(left)
    }
}

/// The one-time setup token the sync provider hands out. It is sent once and never shown again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankTokenInput {
    pub setup_token: String,
}

/// A change to an account. A field left out keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<AccountKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_budget: Option<bool>,
}

/// Closing an account. What it still holds moves to `transfer_account_id` as a transfer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseAccountInput {
    pub transfer_account_id: Option<Id>,
}
