use serde::{Deserialize, Serialize};

use super::{Id, ReferenceLifespan, ReferenceRule, ReferenceSource, ReferenceState};
use crate::Date;

/// The most a title, a term list and a job's rules hold, as the server bounds them.
pub const MAX_REFERENCE_TITLE_CHARS: usize = 120;
pub const MAX_REFERENCE_TERMS: usize = 10;
pub const MAX_REFERENCE_RULES: usize = 20;
/// The file kinds the browser reads for a document.
pub const REFERENCE_FILE_TYPES: &str = ".txt,.csv,.tsv,text/plain,text/csv";

/// Which documents a page lists: one state, a text in the title, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceQuery {
    pub state: Option<ReferenceState>,
    /// Blank narrows nothing.
    pub search: String,
}

/// A pasted text or a text file the browser read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceStoreInput {
    pub title: String,
    pub source: ReferenceSource,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    pub text: String,
    pub lifespan: ReferenceLifespan,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    pub context_terms: Vec<String>,
}

/// What an edit replaces; `None` keeps. A new lifespan uses a done document again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifespan: Option<ReferenceLifespan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Date>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_terms: Option<Vec<String>>,
}

/// One job over a document: the days, one account or all, and its rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceJobInput {
    pub from: Date,
    pub to: Date,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Id>,
    pub include_categorized: bool,
    pub use_model: bool,
    pub rules: Vec<ReferenceRule>,
}

/// A transaction as a question would describe it, for the context test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceContextInput {
    pub payee: String,
    /// Signed minor units.
    pub amount: i64,
    pub date: Date,
}

/// Terms as a person types them: split at commas, trimmed, blanks dropped.
pub fn terms_of(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_owned)
        .collect()
}
