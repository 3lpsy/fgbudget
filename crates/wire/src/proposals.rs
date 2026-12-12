use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

use crate::validate::invalid;
use crate::{BulkPreviousData, BulkSkipReason, ProposalActionData, RuleStoreData};

const MAX_NOTE_CHARS: usize = 500;

/// Where a proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Pending,
    /// Approved and being applied: seen only while that request runs.
    Approved,
    Applied,
    Rejected,
    Expired,
    Failed,
}

impl ProposalState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Applied => "applied",
            Self::Rejected => "rejected",
            Self::Expired => "expired",
            Self::Failed => "failed",
        }
    }
}

/// Who or what asked for the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalOrigin {
    Person,
    ApiKey,
    Assistant,
    Mcp,
    Mail,
    Reference,
}

/// One change of one field a proposal would make, or a row it would leave alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalRowData {
    /// The row it is about: a transaction, a rule, a category, an inbox item.
    pub id: String,
    /// What a person calls it: a payee, a rule's sentence, a category's name.
    pub label: String,
    /// A transaction's date, account and signed amount; null for anything else.
    pub date: Option<String>,
    pub account: Option<String>,
    pub amount: Option<i64>,
    /// Which field changes: `Category`, `Name`, `Budgeted`.
    pub field: String,
    /// The field's words before and after; null where there is nothing (a new row has no
    /// before, a removed one no after).
    pub before: Option<String>,
    pub after: Option<String>,
    /// The same for a field that is money, in minor units.
    pub before_amount: Option<i64>,
    pub after_amount: Option<i64>,
    /// Why the action would leave this row as it is.
    pub skipped: Option<BulkSkipReason>,
}

/// Exactly what approving would change, as the budget stood when it was computed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalPreviewData {
    /// One sentence: `Set category to Groceries on 3 transactions`.
    pub summary: String,
    /// How many things the action changes, and how many it names but leaves alone.
    pub affected: u32,
    pub skipped: u32,
    /// At most 200; `more` counts the rows beyond them.
    pub rows: Vec<ProposalRowData>,
    pub more: u32,
}

/// What takes an applied proposal back: each is one request of the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProposalUndoData {
    /// `POST /transactions/bulk` with `restore` and these rows.
    RestoreTransactions { rows: Vec<BulkPreviousData> },
    /// `POST /transactions/{id}/split-apart`.
    SplitApart { transaction_id: String },
    /// `DELETE /transactions/{id}`.
    DeleteTransaction { transaction_id: String },
    /// `DELETE /rules/{id}`.
    DeleteRule { rule_id: String },
    /// `PUT /rules/{id}` with the rule as it was.
    RestoreRule {
        rule_id: String,
        rule: RuleStoreData,
    },
    /// `POST /rules` with the deleted rule; it comes back under a new id.
    CreateRule { rule: RuleStoreData },
    /// `DELETE /categories/{id}`.
    DeleteCategory { category_id: String },
    /// `PATCH /categories/{id}` with the name it had.
    RenameCategory { category_id: String, name: String },
    /// `POST /categories/{id}/move` to where it was.
    MoveCategory {
        category_id: String,
        group_id: String,
        before_id: Option<String>,
    },
    /// `PATCH /months/{month}/categories/{category_id}` with this amount.
    SetBudgeted {
        month: String,
        category_id: String,
        budgeted: i64,
    },
}

/// Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalData {
    pub id: String,
    /// The action's `type`.
    pub kind: String,
    pub origin: ProposalOrigin,
    /// The conversation, client, message or job it came from, when the origin has one.
    pub origin_ref: Option<String>,
    /// The display name of the user it was made by or for.
    pub proposed_by: Option<String>,
    /// The proposer's reason, as text. Never trusted, never markup.
    pub note: String,
    pub action: ProposalActionData,
    pub preview: ProposalPreviewData,
    pub state: ProposalState,
    /// Why it failed, in a sentence.
    pub reason: Option<String>,
    pub created_at: i64,
    /// When the preview was last replaced because the budget had moved.
    pub revised_at: Option<i64>,
    pub expires_at: i64,
    pub decided_at: Option<i64>,
    pub decided_by: Option<String>,
    /// Present on an applied proposal whose action can be taken back.
    pub undo: Option<ProposalUndoData>,
}

impl ResponsableData for ProposalData {}

fn validate_note(note: &str) -> Result<(), ValidationError> {
    if note.chars().count() <= MAX_NOTE_CHARS {
        Ok(())
    } else {
        Err(invalid("A note is at most 500 characters"))
    }
}

/// `POST /proposals`.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalStoreData {
    #[validate(nested)]
    pub action: ProposalActionData,
    #[serde(default)]
    #[validate(custom(function = "validate_note"))]
    pub note: String,
}

/// How many proposals wait, for the inbox's chip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalCountsData {
    pub enabled: bool,
    pub pending: u32,
}

impl ResponsableData for ProposalCountsData {}

/// A decided proposal and how many still wait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalDecisionData {
    pub proposal: ProposalData,
    pub pending: u32,
}

impl ResponsableData for ProposalDecisionData {}

/// `POST /proposals/{id}/approve`: `revised_at` is the one the person was shown, `0` when it
/// had none. Given, a proposal revised since is not applied: it is stale and waits again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalApproveQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 0, message = "revised_at must not be negative"))]
    pub revised_at: Option<i64>,
}
