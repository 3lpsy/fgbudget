use serde::{Deserialize, Serialize};

use super::{Id, MailState};

/// Which messages a page lists: one state, a text to find in the subject, sender or merchant,
/// or both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailQuery {
    pub state: Option<MailState>,
    /// Blank narrows nothing.
    pub search: String,
}

/// A message a person pastes. It is read at once, as mail that arrived is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailStoreInput {
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    pub text: String,
}

/// A person's corrections. Only the fields given change; an empty text or id clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merchant: Option<String>,
    /// Signed minor units: a purchase is negative.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<i64>,
    /// `YYYY-MM-DD`, or empty to clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Id>,
}

/// What a bulk action does to the named messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailBulkAction {
    /// Set aside: only messages that wait or are pending.
    Ignore,
    /// Takes an ignore by a person back.
    Restore,
    /// Read again, the model too when it is on: messages that wait, are pending or ignored.
    Reprocess,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailBulkInput {
    pub ids: Vec<Id>,
    pub action: MailBulkAction,
}

/// An id a bulk action left alone, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSkip {
    pub id: Id,
    pub reason: String,
}

/// How a bulk action went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailBulkDone {
    pub changed: u32,
    pub skipped: Vec<MailSkip>,
}

impl MailBulkDone {
    /// The ids that were changed, of those sent: what an undo sends back.
    pub fn changed_of(&self, sent: &[Id]) -> Vec<Id> {
        sent.iter()
            .filter(|id| !self.skipped.iter().any(|skip| skip.id == **id))
            .cloned()
            .collect()
    }
}

/// The account transactions made from mail go in; none clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSettingsInput {
    pub account_id: Option<Id>,
}

/// A transaction's long text, kept on the server beside the budget.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionDetails {
    pub transaction_id: Id,
    pub text: String,
    /// RFC 3339; `None` while there is no text.
    pub updated_at: Option<String>,
    /// The received message it is tied to, when it is.
    pub mail_id: Option<Id>,
}

/// The whole text of a transaction's details; empty removes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionDetailsInput {
    pub text: String,
}

/// The most a transaction's details hold, in characters.
pub const MAX_DETAILS_CHARS: usize = 20_000;
