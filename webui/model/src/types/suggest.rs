use serde::{Deserialize, Serialize};

use super::{Confidence, Id};
use crate::Date;

/// What the model proposes for one transaction, to fill a form with. Nothing is applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggested {
    /// None, with `category_name`, when the model named no category the transaction may take.
    pub category_id: Option<Id>,
    pub category_name: Option<String>,
    pub confidence: Confidence,
    /// The model's one line, or a plain sentence saying why there is no category.
    pub reason: String,
    /// The budget's payee of the typed name, on the draft route when it has one.
    #[serde(default)]
    pub payee_id: Option<Id>,
    #[serde(default)]
    pub payee_name: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// A transaction that is not saved yet, as far as the model needs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionDraft {
    pub payee_name: String,
    pub amount: i64,
    pub date: Date,
    pub account_id: Id,
    pub notes: String,
}

/// The transactions to ask the model about in one request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionsInput {
    pub ids: Vec<Id>,
}

/// One asked transaction's answer: a suggestion or the reason it has none, never both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionItem {
    pub id: Id,
    pub suggestion: Option<Suggested>,
    /// `not_found`, `not_applicable`, `model-unavailable` or `model-unusable`.
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestions {
    pub items: Vec<SuggestionItem>,
}
