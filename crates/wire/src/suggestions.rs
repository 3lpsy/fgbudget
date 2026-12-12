use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

use crate::Confidence;
use crate::validate::{invalid, validate_id, validate_ids, validate_notes, validate_typed_payee};

/// The most transactions any server takes in one request for suggestions;
/// `categorizer.suggest_max_items` is at or below it.
pub const SUGGEST_HARD_MAX: usize = 100;

/// What the model proposes for one transaction, for a form to show. Nothing is applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestedData {
    /// Null when the model answered and named no category this transaction may take;
    /// `reason` then says so.
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub confidence: Confidence,
    pub reason: String,
    /// The budget's payee of the typed name, when it has one.
    pub payee_id: Option<String>,
    pub payee_name: Option<String>,
    pub notes: Option<String>,
}

impl ResponsableData for SuggestedData {}

/// A transaction that is not saved yet, as its form holds it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestionDraftData {
    #[validate(custom(function = "validate_typed_payee"))]
    pub payee_name: String,
    pub amount: i64,
    /// `YYYY-MM-DD`.
    pub date: String,
    #[validate(custom(function = "validate_id"))]
    pub account_id: String,
    #[serde(default)]
    #[validate(custom(function = "validate_notes"))]
    pub notes: String,
}

fn validate_asked(ids: &[String]) -> Result<(), ValidationError> {
    if ids.is_empty() || ids.len() > SUGGEST_HARD_MAX {
        return Err(invalid("Name 1 to 100 transactions at a time"));
    }
    validate_ids(ids)
}

/// The transactions to ask about, by id.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestionsData {
    #[validate(custom(function = "validate_asked"))]
    pub ids: Vec<String>,
}

/// Why one transaction of a request got no suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuggestionError {
    #[serde(rename = "model-unavailable")]
    ModelUnavailable,
    #[serde(rename = "model-unusable")]
    ModelUnusable,
    #[serde(rename = "not_found")]
    NotFound,
    /// A transfer, a split or one of its parts, or a row with no payee to go on.
    #[serde(rename = "not_applicable")]
    NotApplicable,
}

/// One asked transaction: its suggestion, or why it has none. Exactly one of the two is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionItemData {
    pub id: String,
    pub suggestion: Option<SuggestedData>,
    pub error: Option<SuggestionError>,
}

/// One entry per distinct id, in the order sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionsResultData {
    pub items: Vec<SuggestionItemData>,
}

impl ResponsableData for SuggestionsResultData {}
