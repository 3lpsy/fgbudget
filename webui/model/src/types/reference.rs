use serde::{Deserialize, Serialize};

use super::{Id, ReferenceJob};
use crate::Date;

/// Where a document is in its lifespan. Only active and expiring ones are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceState {
    Active,
    /// Its day is near; still used.
    Expiring,
    /// Its day passed.
    Stale,
    /// Its one job finished.
    Done,
}

impl ReferenceState {
    pub const ALL: [Self; 4] = [Self::Active, Self::Expiring, Self::Stale, Self::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Expiring => "expiring",
            Self::Stale => "stale",
            Self::Done => "done",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "In use",
            Self::Expiring => "Expiring soon",
            Self::Stale => "Expired",
            Self::Done => "Done",
        }
    }

    pub fn is_used(self) -> bool {
        matches!(self, Self::Active | Self::Expiring)
    }
}

/// How long a document is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceLifespan {
    /// One job, then done.
    #[default]
    Job,
    /// Through the day in `until`.
    Until,
    Forever,
}

impl ReferenceLifespan {
    pub const ALL: [Self; 3] = [Self::Job, Self::Until, Self::Forever];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Job => "job",
            Self::Until => "until",
            Self::Forever => "forever",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Job => "For one job",
            Self::Until => "Until a day",
            Self::Forever => "Until deleted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceSource {
    #[default]
    Paste,
    /// A text file read in the browser; only its name is kept.
    Upload,
}

/// One document as a list shows it. Every text in it is a person's: shown as text only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceDocument {
    pub id: Id,
    pub title: String,
    pub source: ReferenceSource,
    pub file_name: Option<String>,
    pub chars: u32,
    pub lines: u32,
    pub lifespan: ReferenceLifespan,
    pub until: Option<Date>,
    pub state: ReferenceState,
    pub context_terms: Vec<String>,
    /// RFC 3339.
    pub created_at: String,
    pub updated_at: String,
    pub done_at: Option<String>,
}

impl ReferenceDocument {
    /// How long it is kept, in words.
    pub fn lifespan_words(&self) -> String {
        match (self.lifespan, self.until) {
            (ReferenceLifespan::Until, Some(day)) => format!("Until {day}"),
            (lifespan, _) => lifespan.label().to_owned(),
        }
    }
}

/// One document in full, with what a job and a question would read and its latest jobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceDetail {
    pub document: ReferenceDocument,
    pub text: String,
    /// Lines with a day and an amount: what a job ties.
    pub entries: u32,
    pub passages: u32,
    pub jobs: Vec<ReferenceJob>,
}

/// A budget's documents by state, and the limits. All zero and `enabled` false while off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceSummary {
    #[serde(default)]
    pub max_pdf_bytes: u32,
    pub enabled: bool,
    pub is_model_on: bool,
    pub is_proposals_on: bool,
    pub active: u32,
    pub expiring: u32,
    pub stale: u32,
    pub done: u32,
    pub max_documents: u32,
    pub max_document_chars: u32,
    pub context_chars: u32,
}

impl ReferenceSummary {
    pub fn count(&self, state: ReferenceState) -> u32 {
        match state {
            ReferenceState::Active => self.active,
            ReferenceState::Expiring => self.expiring,
            ReferenceState::Stale => self.stale,
            ReferenceState::Done => self.done,
        }
    }

    pub fn total(&self) -> u32 {
        self.active + self.expiring + self.stale + self.done
    }
}
