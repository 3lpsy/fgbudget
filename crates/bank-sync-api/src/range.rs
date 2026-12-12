use chrono::NaiveDate;

/// A span of days a person names, and the linked budget accounts it is read for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeInput {
    /// The first day, inclusive.
    pub from: NaiveDate,
    /// The last day, inclusive.
    pub to: NaiveDate,
    /// Budget accounts the connection feeds. None: every one of them.
    pub account_ids: Option<Vec<String>>,
}

/// What the bridge returned for one linked account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Returned {
    /// The budget account the link feeds.
    pub account_id: String,
    /// False when the answer did not hold the account at all.
    pub is_reported: bool,
    pub posted: u32,
    pub pending: u32,
    /// The UTC days of the oldest and the newest posted row.
    pub oldest: Option<NaiveDate>,
    pub newest: Option<NaiveDate>,
    /// The UTC day of the bridge's balance date: how fresh its copy of the account is.
    pub balance_day: Option<NaiveDate>,
}

/// What the bridge returned for a named range, as a CSV. Nothing of it reached the budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeExport {
    /// Whether rows the bank has not posted were asked for.
    pub include_pending: bool,
    /// One per chosen account, in the links' order.
    pub returned: Vec<Returned>,
    /// A header line, then one line per transaction.
    pub csv: String,
    /// The bridge's notices, cleaned for display.
    pub notices: Vec<String>,
}

/// A person's sync of a named range as the HTTP layer answers it: per account what the
/// bridge returned and what the import did, and the inbox duplicates it opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeSynced {
    /// In the links' order.
    pub accounts: Vec<RangeAccount>,
    /// Pairs of bank rows in two accounts that were linked as one transfer.
    pub transfers: u32,
    /// The provider's notices and what could not be imported, cleaned for display.
    pub notices: Vec<String>,
    pub duplicates: u32,
}

/// One linked account's share of a range sync: counts, nothing a row says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeAccount {
    pub returned: Returned,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub skipped: u32,
    /// `skipped` by reason, each named as the API names it.
    pub skips: Vec<(&'static str, u32)>,
    /// False when the bank did not report the account or the budget refused its import.
    pub is_imported: bool,
}
