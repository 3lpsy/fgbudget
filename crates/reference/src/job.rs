use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_orm::reference_job::Model;
use serde::{Deserialize, Serialize};

use crate::ReferenceError;

/// The most result rows a job keeps, and the most characters of an entry each shows.
pub const MAX_RESULTS: usize = 200;
pub const MAX_ENTRY_CHARS: usize = 200;

/// Which transactions a job looks at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobScope {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// One on-budget account; none is all of them.
    pub account_id: Option<String>,
    /// Categorized transactions too, so a past category may be changed.
    pub include_categorized: bool,
    /// Ask the categorizer about what no rule decided.
    pub use_model: bool,
}

/// When a tied entry's text holds `contains` (lower case), the transaction gets the category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRule {
    pub contains: String,
    pub category_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Done,
    Failed,
}

impl JobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    fn parse(text: &str) -> Result<Self, ReferenceError> {
        match text {
            "running" => Ok(Self::Running),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            _ => Err(ReferenceError::Stored("job state")),
        }
    }
}

/// Why a job did not finish, as a closed class: nothing of the budget or the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobFailure {
    /// The server stopped while it ran.
    Interrupted,
    /// The budget could not be read.
    Budget,
    /// The document was deleted or stopped being used.
    Document,
    /// Proposals were switched off, or none could be filed.
    Proposals,
}

impl JobFailure {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interrupted => "interrupted",
            Self::Budget => "budget",
            Self::Document => "document",
            Self::Proposals => "proposals",
        }
    }

    fn parse(text: &str) -> Result<Self, ReferenceError> {
        match text {
            "interrupted" => Ok(Self::Interrupted),
            "budget" => Ok(Self::Budget),
            "document" => Ok(Self::Document),
            "proposals" => Ok(Self::Proposals),
            _ => Err(ReferenceError::Stored("job failure")),
        }
    }
}

/// What a job counted. `tied` and `unclear` are entries; the rest are transactions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JobCounts {
    pub in_scope: u32,
    pub entries: u32,
    pub tied: u32,
    pub unclear: u32,
    pub by_rule: u32,
    pub by_model: u32,
    /// Decided, and already in that category.
    pub unchanged: u32,
    pub proposed: u32,
    /// Decided, but the pending queue was full or the preview refused it.
    pub not_proposed: u32,
    /// Asked, and the model gave no usable answer.
    pub model_failed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    Rule,
    Model,
}

/// One transaction a job decided a category for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobResult {
    pub transaction_id: String,
    /// The tied entry's text, cut; none when the model decided from passages alone.
    pub entry: Option<String>,
    pub category_id: String,
    pub decided_by: DecidedBy,
    pub is_proposed: bool,
}

/// A job as kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub document_id: String,
    pub state: JobState,
    pub failure: Option<JobFailure>,
    pub scope: JobScope,
    pub rules: Vec<JobRule>,
    pub counts: JobCounts,
    pub proposal_ids: Vec<String>,
    pub results: Vec<JobResult>,
    pub created_by: Option<String>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

fn read<T: serde::de::DeserializeOwned>(
    text: &str,
    what: &'static str,
) -> Result<T, ReferenceError> {
    serde_json::from_str(text).map_err(|_| ReferenceError::Stored(what))
}

pub(crate) fn json<T: Serialize>(value: &T, what: &'static str) -> Result<String, ReferenceError> {
    serde_json::to_string(value).map_err(|_| ReferenceError::Stored(what))
}

impl Job {
    pub(crate) fn from_row(row: Model) -> Result<Self, ReferenceError> {
        Ok(Self {
            state: JobState::parse(&row.state)?,
            failure: row.failure.as_deref().map(JobFailure::parse).transpose()?,
            scope: read(&row.scope, "job scope")?,
            rules: read(&row.rules, "job rules")?,
            counts: read(&row.counts, "job counts")?,
            proposal_ids: read(&row.proposal_ids, "job proposals")?,
            results: read(&row.results, "job results")?,
            id: row.id,
            document_id: row.document_id,
            created_by: row.created_by,
            started_at: row.started_at,
            finished_at: row.finished_at,
        })
    }
}

/// What a finished job keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finished {
    pub counts: JobCounts,
    pub proposal_ids: Vec<String>,
    pub results: Vec<JobResult>,
}
