use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::{validate_day, validate_ids};

/// A span of days to read from the bridge again, for some or all of a connection's accounts.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankRangeData {
    /// `YYYY-MM-DD`, the first day.
    #[validate(custom(function = "validate_day"))]
    pub from: String,
    /// `YYYY-MM-DD`, the last day, included.
    #[validate(custom(function = "validate_day"))]
    pub to: String,
    /// Budget accounts the connection feeds. Left out: every one of them.
    #[serde(default)]
    #[validate(length(min = 1, max = 200), custom(function = "validate_ids"))]
    pub account_ids: Option<Vec<String>>,
}

/// `BankRangeData` for an export, which may ask for pending rows whatever the server imports.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BankRangeExportInputData {
    #[validate(custom(function = "validate_day"))]
    pub from: String,
    #[validate(custom(function = "validate_day"))]
    pub to: String,
    #[serde(default)]
    #[validate(length(min = 1, max = 200), custom(function = "validate_ids"))]
    pub account_ids: Option<Vec<String>>,
    /// Left out: the server's `bank_sync.include_pending`.
    #[serde(default)]
    pub include_pending: Option<bool>,
}

/// What the bridge returned for one linked account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeReturnedData {
    /// The budget account.
    pub account_id: String,
    /// False when the bridge's answer left the account out.
    pub reported: bool,
    /// Rows the bank has posted, and rows it has not.
    pub posted: u32,
    pub pending: u32,
    /// The UTC days of the oldest and the newest posted row, `YYYY-MM-DD`.
    pub oldest: Option<String>,
    pub newest: Option<String>,
}

/// Rows an import left out for one reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankSkipData {
    pub reason: String,
    pub count: u32,
}

/// One linked account of a range sync: what the bridge returned and what the import did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeAccountData {
    pub returned: BankRangeReturnedData,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub skipped: u32,
    /// `skipped` by reason.
    pub skipped_reasons: Vec<BankSkipData>,
    /// False when the bridge left the account out or the budget refused its import.
    pub imported: bool,
}

/// What a sync of a named range did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeSyncData {
    pub from: String,
    pub to: String,
    pub accounts: Vec<BankRangeAccountData>,
    /// Pairs of rows linked as one transfer.
    pub transfers: u32,
    /// Possible duplicates of hand-entered transactions, opened in the inbox.
    pub duplicates: u32,
    /// The bridge's notices and what could not be imported, cleaned for display.
    pub notices: Vec<String>,
}

impl ResponsableData for BankRangeSyncData {}

/// What the bridge returned for a named range, as a CSV. Nothing of it was imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankRangeExportData {
    pub from: String,
    pub to: String,
    pub include_pending: bool,
    pub accounts: Vec<BankRangeReturnedData>,
    /// A name for the download.
    pub file_name: String,
    /// A header line, then one line per transaction.
    pub csv: String,
    pub notices: Vec<String>,
}

impl ResponsableData for BankRangeExportData {}
