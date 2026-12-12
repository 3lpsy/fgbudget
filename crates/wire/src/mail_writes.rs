use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::checks::{check_id, check_line, check_text, done};
use crate::validate::{invalid, validate_id, validate_ids};
use crate::{BULK_HARD_MAX, MailState};

const MAX_SUBJECT_CHARS: usize = 300;
const MAX_ADDRESS_CHARS: usize = 254;
const MAX_TEXT_CHARS: usize = 100_000;
const MAX_MERCHANT_CHARS: usize = 255;
const MAX_ORDER_CHARS: usize = 64;
/// The long text beside a transaction's notes.
pub const MAX_DETAILS_CHARS: usize = 20_000;

/// `POST /mail`: a message a person pastes. It is read at once, as mail that arrived is.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailStoreData {
    pub subject: String,
    #[serde(default)]
    pub sender: Option<String>,
    pub text: String,
}

impl Validate for MailStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_line(
            &mut errors,
            "subject",
            Some(&self.subject),
            MAX_SUBJECT_CHARS,
        );
        let is_address = |address: &str| {
            address.contains('@')
                && address.chars().count() <= MAX_ADDRESS_CHARS
                && !address.chars().any(|c| c.is_whitespace() || c.is_control())
        };
        if self
            .sender
            .as_deref()
            .is_some_and(|sender| !is_address(sender))
        {
            errors.add("sender", invalid("A sender is one email address"));
        }
        if self.text.trim().is_empty() {
            errors.add("text", invalid("Paste the message's text"));
        }
        check_text(&mut errors, "text", &self.text, MAX_TEXT_CHARS);
        done(errors)
    }
}

/// `PATCH /mail/{id}`: a person's corrections. A given field wins over what was read; an
/// empty text or id clears it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailUpdateData {
    #[serde(default)]
    pub merchant: Option<String>,
    /// Signed minor units: a purchase is negative.
    #[serde(default)]
    pub amount: Option<i64>,
    /// `YYYY-MM-DD`, or empty to clear.
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub order_number: Option<String>,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
}

impl Validate for MailUpdateData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_line(
            &mut errors,
            "merchant",
            self.merchant.as_deref(),
            MAX_MERCHANT_CHARS,
        );
        check_line(
            &mut errors,
            "order_number",
            self.order_number.as_deref(),
            MAX_ORDER_CHARS,
        );
        if self
            .amount
            .is_some_and(|amount| amount == 0 || amount.unsigned_abs() > 100_000_000_000)
        {
            errors.add("amount", invalid("An amount is not zero and within range"));
        }
        let is_bad_day = |day: &str| !day.is_empty() && day.len() != 10;
        if self.date.as_deref().is_some_and(is_bad_day) {
            errors.add("date", invalid("A day is written YYYY-MM-DD"));
        }
        check_id(&mut errors, "payee_id", self.payee_id.as_deref());
        check_id(&mut errors, "category_id", self.category_id.as_deref());
        check_id(&mut errors, "account_id", self.account_id.as_deref());
        done(errors)
    }
}

/// `POST /mail/{id}/assign`: the transaction a message is about.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailAssignData {
    pub transaction_id: String,
}

impl Validate for MailAssignData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if let Err(error) = validate_id(&self.transaction_id) {
            errors.add("transaction_id", error);
        }
        done(errors)
    }
}

/// What a bulk action does to the named messages.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailBulkAction {
    /// Set aside: only messages waiting or pending.
    Ignore,
    /// Takes an ignore by a person back.
    Restore,
    /// Read again, the model too when it is on: only messages waiting, pending or ignored.
    Reprocess,
    Delete,
}

/// `POST /mail/bulk`.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailBulkData {
    pub ids: Vec<String>,
    pub action: MailBulkAction,
}

impl Validate for MailBulkData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if self.ids.is_empty() || self.ids.len() > BULK_HARD_MAX {
            errors.add("ids", invalid("Name 1 to 5000 messages"));
        }
        if let Err(error) = validate_ids(&self.ids) {
            errors.add("ids", error);
        }
        done(errors)
    }
}

/// `PUT /mail/settings`: the account transactions made from mail go in; empty clears it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailSettingsData {
    pub account_id: Option<String>,
}

impl Validate for MailSettingsData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_id(&mut errors, "account_id", self.account_id.as_deref());
        done(errors)
    }
}

/// `PUT /transactions/{id}/details`: the whole text; empty removes it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionDetailsStoreData {
    pub text: String,
}

impl Validate for TransactionDetailsStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_text(&mut errors, "text", &self.text, MAX_DETAILS_CHARS);
        done(errors)
    }
}

/// `GET /mail/page`: received, newest first, narrowed by state, reason and a text to find in
/// the subject, sender or merchant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailPageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<MailState>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl MailPageQuery {
    /// The text to find, or none when it is blank.
    pub fn wanted(&self) -> Option<&str> {
        Some(self.search.trim()).filter(|text| !text.is_empty())
    }
}

impl Validate for MailPageQuery {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if let Err(error) = crate::validate::validate_search(&self.search) {
            errors.add("search", error);
        }
        if self.size == Some(0) {
            errors.add("size", invalid("size is at least 1"));
        }
        if self
            .after
            .as_ref()
            .is_some_and(|after| after.is_empty() || after.len() > 2048)
        {
            errors.add("after", invalid("after is a page's next"));
        }
        done(errors)
    }
}
