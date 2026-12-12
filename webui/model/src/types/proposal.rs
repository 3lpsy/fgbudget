use serde::{Deserialize, Serialize};

use super::{Id, Previous, ProposalAction, RuleInput};
use crate::Month;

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

impl ProposalOrigin {
    /// The origin in plain words, as a card names it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::ApiKey => "API key",
            Self::Assistant => "Assistant",
            Self::Mcp => "Connected tool",
            Self::Mail => "Mail",
            Self::Reference => "Reference list",
        }
    }
}

/// One change of one field a proposal would make, or a row it would leave alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalRow {
    /// The row it is about; empty for something the action would make.
    pub id: Id,
    /// What a person calls it: a payee, a rule's sentence, a category's name.
    pub label: String,
    /// A transaction's day (`YYYY-MM-DD`) or a budgeted amount's month (`YYYY-MM`).
    pub date: Option<String>,
    pub account: Option<String>,
    pub amount: Option<i64>,
    /// Which field changes: `Category`, `Name`, `Budgeted`.
    pub field: String,
    pub before: Option<String>,
    pub after: Option<String>,
    /// The same for a field that is money, in minor units.
    pub before_amount: Option<i64>,
    pub after_amount: Option<i64>,
    /// Why the action would leave this row as it is, as `Skipped::reason` names it.
    pub skipped: Option<String>,
}

/// Exactly what approving would change, as the budget stood when it was computed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalPreview {
    /// One sentence: `Set category to Groceries on 3 transactions`.
    pub summary: String,
    pub affected: u32,
    pub skipped: u32,
    /// At most 200; `more` counts the rows beyond them.
    pub rows: Vec<ProposalRow>,
    pub more: u32,
}

/// What takes an applied proposal back: each is one call of the backend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProposalUndo {
    RestoreTransactions {
        rows: Vec<Previous>,
    },
    SplitApart {
        transaction_id: Id,
    },
    DeleteTransaction {
        transaction_id: Id,
    },
    DeleteRule {
        rule_id: Id,
    },
    RestoreRule {
        rule_id: Id,
        rule: RuleInput,
    },
    /// The deleted rule comes back under a new id.
    CreateRule {
        rule: RuleInput,
    },
    DeleteCategory {
        category_id: Id,
    },
    RenameCategory {
        category_id: Id,
        name: String,
    },
    MoveCategory {
        category_id: Id,
        group_id: Id,
        before_id: Option<Id>,
    },
    SetBudgeted {
        month: Month,
        category_id: Id,
        budgeted: i64,
    },
}

/// A stored change that waits for a person. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: Id,
    /// The action's `type`.
    pub kind: String,
    pub origin: ProposalOrigin,
    /// The conversation, client, message or job it came from, when the origin has one.
    pub origin_ref: Option<String>,
    /// The display name of the user it was made by or for.
    pub proposed_by: Option<String>,
    /// The proposer's reason. Text, never markup.
    pub note: String,
    pub action: ProposalAction,
    pub preview: ProposalPreview,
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
    pub undo: Option<ProposalUndo>,
}

impl Proposal {
    pub fn is_pending(&self) -> bool {
        self.state == ProposalState::Pending
    }

    /// Who or what proposed it: `Assistant, for Sam`, or the person alone.
    pub fn proposer(&self) -> String {
        match (self.origin, &self.proposed_by) {
            (ProposalOrigin::Person, Some(name)) => name.clone(),
            (origin, Some(name)) => format!("{}, for {name}", origin.label()),
            (origin, None) => origin.label().to_owned(),
        }
    }
}

/// How many proposals wait. `enabled` is false on a server with proposals switched off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalCounts {
    pub enabled: bool,
    pub pending: u32,
}

/// A decided proposal and how many still wait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalDecision {
    pub proposal: Proposal,
    pub pending: u32,
}
