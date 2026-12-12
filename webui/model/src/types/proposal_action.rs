use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Id, ProposalUndo, RuleInput, TransactionInput};
use crate::Month;

/// What a proposal would do once approved: the input of a write the backend already has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProposalAction {
    BudgetChange {
        change: serde_json::Value,
    },
    /// `category_id` always travels: null takes the category off.
    SetCategory {
        transaction_ids: Vec<Id>,
        category_id: Option<Id>,
    },
    CreateRule {
        rule: RuleInput,
    },
    UpdateRule {
        rule_id: Id,
        rule: RuleInput,
    },
    DeleteRule {
        rule_id: Id,
    },
    CreateCategory {
        group_id: Id,
        name: String,
    },
    RenameCategory {
        category_id: Id,
        name: String,
    },
    /// Into `group_id`, before `before_id` or last.
    MoveCategory {
        category_id: Id,
        group_id: Id,
        #[serde(default)]
        before_id: Option<Id>,
    },
    SetBudgeted {
        month: Month,
        category_id: Id,
        budgeted: i64,
    },
    /// Merges `other_id` into `transaction_id`, which keeps its id.
    MergeTransactions {
        transaction_id: Id,
        other_id: Id,
    },
    LinkTransfer {
        transaction_id: Id,
        other_id: Id,
    },
    /// Takes the sure suggestion of each named inbox item.
    AcceptInbox {
        item_ids: Vec<Id>,
    },
    CreateTransaction {
        transaction: TransactionInput,
    },
}

impl ProposalAction {
    /// The action's `type`, as a proposal's `kind` names it.
    pub fn kind(&self) -> &str {
        match self {
            Self::BudgetChange { change } => {
                change["operation"].as_str().unwrap_or("budget_change")
            }
            Self::SetCategory { .. } => "set_category",
            Self::CreateRule { .. } => "create_rule",
            Self::UpdateRule { .. } => "update_rule",
            Self::DeleteRule { .. } => "delete_rule",
            Self::CreateCategory { .. } => "create_category",
            Self::RenameCategory { .. } => "rename_category",
            Self::MoveCategory { .. } => "move_category",
            Self::SetBudgeted { .. } => "set_budgeted",
            Self::MergeTransactions { .. } => "merge_transactions",
            Self::LinkTransfer { .. } => "link_transfer",
            Self::AcceptInbox { .. } => "accept_inbox",
            Self::CreateTransaction { .. } => "create_transaction",
        }
    }
}

/// `POST /proposals`: the change and the proposer's reason, 500 characters at most.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalInput {
    pub action: ProposalAction,
    pub note: String,
}

/// One decision for many proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProposalBulkAction {
    Approve,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalBulkInput {
    pub ids: Vec<Id>,
    pub action: ProposalBulkAction,
    /// Each approval's `revised_at` as the person saw it; an id left out had none. Without
    /// the map an approval is of whatever preview is stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revised_at: Option<BTreeMap<Id, i64>>,
}

/// Why a bulk decision left one proposal as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalSkipReason {
    NotFound,
    /// Already decided, or expired.
    NotPending,
    /// The budget moved since; its preview was replaced and it still waits.
    Stale,
    /// It could not be applied; the proposal says why.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalSkip {
    pub id: Id,
    pub reason: ProposalSkipReason,
}

/// What a bulk decision did, what takes each applied one back, and how many still wait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalBulkDone {
    pub applied: u32,
    pub skipped: Vec<ProposalSkip>,
    pub undo: Vec<ProposalUndo>,
    pub pending: u32,
}
