use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// Where a document is in its lifespan, on the budget zone's today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceState {
    Active,
    /// Its day is near; still used.
    Expiring,
    /// Its day has passed; not used.
    Stale,
    /// Its one job finished; not used.
    Done,
}

/// How long a document is used.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceLifespan {
    /// One job, then done.
    Job,
    /// Through the day in `until`.
    Until,
    Forever,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceSource {
    Paste,
    /// Imported text with the original file's name.
    Upload,
}

/// One document as a list shows it. Text fields are a person's, cleaned: shown as text, never
/// as markup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceDocumentData {
    pub id: String,
    pub title: String,
    pub source: ReferenceSource,
    pub file_name: Option<String>,
    pub chars: u32,
    pub lines: u32,
    pub lifespan: ReferenceLifespan,
    /// `YYYY-MM-DD`, for `until`.
    pub until: Option<String>,
    pub state: ReferenceState,
    pub context_terms: Vec<String>,
    /// RFC 3339.
    pub created_at: String,
    pub updated_at: String,
    pub done_at: Option<String>,
}

impl ResponsableData for ReferenceDocumentData {}

/// One document in full: its text, what a job would read from it, and its latest jobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceDetailData {
    pub document: ReferenceDocumentData,
    pub text: String,
    /// Lines with a day and an amount: what a job ties.
    pub entries: u32,
    /// What context is chosen from.
    pub passages: u32,
    pub jobs: Vec<ReferenceJobData>,
}

impl ResponsableData for ReferenceDetailData {}

/// The counts of a budget's documents. All zero, and `enabled` false, while the feature is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceSummaryData {
    /// Zero when PDF import is unavailable.
    #[serde(default)]
    pub max_pdf_bytes: u32,
    pub enabled: bool,
    /// A job may ask the model.
    pub is_model_on: bool,
    /// Jobs file proposals, so they need these on.
    pub is_proposals_on: bool,
    pub active: u32,
    pub expiring: u32,
    pub stale: u32,
    pub done: u32,
    pub max_documents: u32,
    pub max_document_chars: u32,
    /// 0: no question carries context.
    pub context_chars: u32,
}

impl ResponsableData for ReferenceSummaryData {}

/// Cleaned text ready for the ordinary Add form. The PDF itself is discarded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePdfText {
    pub text: String,
}
impl ResponsableData for ReferencePdfText {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceJobState {
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceJobFailure {
    /// The server stopped while it ran.
    Interrupted,
    Budget,
    /// The document was deleted or stopped being used.
    Document,
    /// Proposals were switched off.
    Proposals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceDecidedBy {
    Rule,
    Model,
}

/// When a tied entry's text holds `contains`, the transaction gets the category.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceRuleData {
    pub contains: String,
    pub category_id: String,
}

/// Which transactions a job looks at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceScopeData {
    /// `YYYY-MM-DD`, both included.
    pub from: String,
    pub to: String,
    pub account_id: Option<String>,
    pub include_categorized: bool,
    pub use_model: bool,
}

/// What a job counted. `tied` and `unclear` count entries; the rest count transactions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceCountsData {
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
pub struct ReferenceResultData {
    pub transaction_id: String,
    /// The tied entry's line, cut to 200 characters.
    pub entry: Option<String>,
    pub category_id: String,
    pub decided_by: ReferenceDecidedBy,
    pub is_proposed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceJobData {
    pub id: String,
    pub document_id: String,
    pub state: ReferenceJobState,
    pub failure: Option<ReferenceJobFailure>,
    pub scope: ReferenceScopeData,
    pub rules: Vec<ReferenceRuleData>,
    pub counts: ReferenceCountsData,
    /// The proposals it filed, each for one category; approved in the inbox.
    pub proposal_ids: Vec<String>,
    pub results: Vec<ReferenceResultData>,
    /// RFC 3339.
    pub started_at: String,
    pub finished_at: Option<String>,
}

impl ResponsableData for ReferenceJobData {}

/// A passage a question about a transaction would carry, and its document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencePassageData {
    pub document_id: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceContextData {
    pub passages: Vec<ReferencePassageData>,
}

impl ResponsableData for ReferenceContextData {}
