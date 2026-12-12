use serde::{Deserialize, Serialize};

use super::Id;
use crate::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceJobState {
    Running,
    Done,
    Failed,
}

impl ReferenceJobState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceJobFailure {
    Interrupted,
    Budget,
    Document,
    Proposals,
}

impl ReferenceJobFailure {
    pub fn label(self) -> &'static str {
        match self {
            Self::Interrupted => "The server stopped while it ran",
            Self::Budget => "The budget could not be read",
            Self::Document => "The document was deleted while it ran",
            Self::Proposals => "Proposals were switched off",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceDecidedBy {
    Rule,
    Model,
}

/// When a tied line holds `contains`, its transaction gets the category.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceRule {
    pub contains: String,
    pub category_id: Id,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceScope {
    pub from: Date,
    pub to: Date,
    pub account_id: Option<Id>,
    pub include_categorized: bool,
    pub use_model: bool,
}

/// `tied` and `unclear` count lines; the rest count transactions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceCounts {
    pub in_scope: u32,
    pub entries: u32,
    pub tied: u32,
    pub unclear: u32,
    pub by_rule: u32,
    pub by_model: u32,
    pub unchanged: u32,
    pub proposed: u32,
    pub not_proposed: u32,
    pub model_failed: u32,
}

/// One transaction a job decided a category for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceResult {
    pub transaction_id: Id,
    pub entry: Option<String>,
    pub category_id: Id,
    pub decided_by: ReferenceDecidedBy,
    pub is_proposed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceJob {
    pub id: Id,
    pub document_id: Id,
    pub state: ReferenceJobState,
    pub failure: Option<ReferenceJobFailure>,
    pub scope: ReferenceScope,
    pub rules: Vec<ReferenceRule>,
    pub counts: ReferenceCounts,
    /// One per category; approved on the Proposals page.
    pub proposal_ids: Vec<Id>,
    pub results: Vec<ReferenceResult>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// A passage a question about a transaction would carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePassage {
    pub document_id: Id,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceContext {
    pub passages: Vec<ReferencePassage>,
}
