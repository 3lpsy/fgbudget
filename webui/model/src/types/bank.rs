use serde::{Deserialize, Serialize};

use super::{BankConnection, Id};
use crate::Date;

/// The budget's bank connections, oldest first. `enabled` is false on a server without bank
/// sync, and the list is then empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankConnections {
    pub enabled: bool,
    pub connections: Vec<BankConnection>,
}

/// One account the bank offers through a connection, with its link if it has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccount {
    pub external_id: String,
    pub name: String,
    pub institution: Option<String>,
    /// The institution's domain, when the bank gives one.
    #[serde(default)]
    pub institution_domain: Option<String>,
    pub currency: String,
    /// The bank's own figure, in minor units.
    pub balance: Option<i64>,
    /// The budget account it feeds.
    pub account_id: Option<Id>,
    /// The first day imported.
    pub sync_start: Option<Date>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccounts {
    pub enabled: bool,
    pub accounts: Vec<ProviderAccount>,
    /// The connection used its day of requests, so the bank was not asked: `accounts` is
    /// empty and `retry_after_secs` says when it can be asked again.
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub retry_after_secs: Option<u32>,
}

/// Links a bank's account to a budget account. Without `sync_start` the server chooses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankLinkInput {
    pub account_id: Id,
    /// The bank's name for the account, as the list of its accounts gave it.
    pub external_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_start: Option<Date>,
}

/// What asking for a sync did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncRequestState {
    Started,
    /// One is under way already and does the same work.
    Running,
    /// Every bank was asked too recently; nothing began.
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRequest {
    pub state: SyncRequestState,
    /// How long until a bank may be asked again, when `state` is `Waiting`.
    pub retry_after_secs: Option<u32>,
}

/// A span of days to read from a connection's bank again, both ends included, for some of
/// the budget accounts it feeds. Without `account_ids`, all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeInput {
    pub from: Date,
    pub to: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_ids: Option<Vec<Id>>,
}

/// `BankRangeInput` for an export, which may ask for rows the bank has not posted whatever
/// the server imports. Without `include_pending` the server's setting decides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeExportInput {
    pub from: Date,
    pub to: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_ids: Option<Vec<Id>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_pending: Option<bool>,
}

/// What the bank returned for one linked account, before any import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeReturned {
    /// The budget account.
    pub account_id: Id,
    /// False when the bank's answer left the account out.
    pub reported: bool,
    pub posted: u32,
    pub pending: u32,
    /// The days of the oldest and the newest posted row.
    pub oldest: Option<Date>,
    pub newest: Option<Date>,
}

/// Rows an import left out for one reason, as the server names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankSkip {
    pub reason: String,
    pub count: u32,
}

/// One linked account of a range sync: what the bank returned and what importing it did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeAccount {
    pub returned: BankRangeReturned,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub skipped: u32,
    pub skipped_reasons: Vec<BankSkip>,
    /// False when the bank left the account out or the budget refused its import.
    pub imported: bool,
}

/// What a sync of a named range did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeSync {
    pub from: Date,
    pub to: Date,
    pub accounts: Vec<BankRangeAccount>,
    pub transfers: u32,
    /// Possible duplicates of hand-entered transactions, opened in the inbox.
    pub duplicates: u32,
    pub notices: Vec<String>,
}

/// What the bank returned for a named range, as a CSV. Nothing of it was imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeExport {
    pub from: Date,
    pub to: Date,
    pub include_pending: bool,
    pub accounts: Vec<BankRangeReturned>,
    pub file_name: String,
    pub csv: String,
    pub notices: Vec<String>,
}
