use chrono::NaiveDate;

use crate::Institution;

/// One account the bank reports for a connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderAccount {
    pub external_id: String,
    pub name: String,
    /// The bank or card issuer it belongs to; one connection may offer accounts of several.
    pub institution: Option<Institution>,
    pub currency: String,
    /// Minor units; none when the bank's figure is not a plain amount.
    pub balance: Option<i64>,
}

/// Which account at the bank feeds which budget account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkInput {
    pub external_id: String,
    /// The bank's name for it, as `provider_accounts` listed it.
    pub external_name: String,
    pub account_id: String,
    /// Nothing dated before this day is imported. None: `first_sync_days` before today.
    pub sync_start: Option<NaiveDate>,
}
