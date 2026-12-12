use fgbudget_utils::constants::{
    VALIDATION_BUDGET_REQUIRED_CODE, VALIDATION_INVALID_CODE, VALIDATION_PARSING_CODE,
};
use fgbudget_utils::status_for_code;
use fgbudget_wire_meta::ApiError;
use serde_json::{Map, Value as Json};

/// The most bytes one answer may take as JSON. Past it the call is refused, never cut.
pub const MAX_ANSWER_BYTES: usize = 256 * 1024;

/// The code of an answer refused for its size.
pub const TOO_LARGE_CODE: &str = "too-large";

// The fields an API error names for the request as a whole rather than one argument.
const WHOLE: [&str; 4] = ["request", "id", "data", "params"];

/// How a call ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The answer, always an object.
    Done(Map<String, Json>),
    /// Refused with one of the house's codes and words a model can act on. Neither repeats
    /// what the arguments said.
    Refused { code: String, message: String },
    /// The server's own fault. Nothing about it is shown.
    Failed,
}

impl Outcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Done(_) => "done",
            Self::Refused { .. } => "refused",
            Self::Failed => "failed",
        }
    }

    pub(crate) fn refused(code: &str, message: impl Into<String>) -> Self {
        Self::Refused {
            code: code.to_owned(),
            message: message.into(),
        }
    }

    /// An answer, refused when it is too large to hand to a model.
    pub(crate) fn answer(answer: Json) -> Self {
        let Json::Object(map) = answer else {
            return Self::Failed;
        };
        let size = serde_json::to_vec(&map).map_or(usize::MAX, |bytes| bytes.len());
        if size > MAX_ANSWER_BYTES {
            let message = "The answer is too large: ask for a smaller page (size) or narrow it";
            return Self::refused(TOO_LARGE_CODE, message);
        }
        Self::Done(map)
    }

    /// A successful write stays successful if its receipt exceeds the response limit.
    pub(crate) fn changed(answer: Json) -> Self {
        let mut summary = serde_json::json!({"result_omitted":true});
        for field in ["id", "transaction_id", "state", "kind", "origin"] {
            if let Some(id) = answer[field].as_str() {
                summary[field] = Json::String(id.to_owned());
            }
        }
        for field in ["document", "message", "item"] {
            if let Some(id) = answer[field]["id"].as_str() {
                summary["id"] = Json::String(id.to_owned());
            }
        }
        if let Some(count) = answer["applied"].as_u64() {
            summary["applied"] = Json::from(count);
        }
        if let Some(rows) = answer["skipped"].as_array() {
            summary["skipped_count"] = Json::from(rows.len());
        }
        match Self::answer(answer) {
            Self::Refused { code, .. } if code == TOO_LARGE_CODE => Self::answer(summary),
            result => result,
        }
    }

    /// An API error as a tool's outcome: a refusal by its first code, or a failure.
    pub(crate) fn from_error(error: &ApiError) -> Self {
        if error.status() >= 500 {
            return Self::Failed;
        }
        let Some((field, code, message)) = error.first() else {
            return Self::refused(VALIDATION_INVALID_CODE, "The arguments cannot be used");
        };
        let is_house = status_for_code(&code).is_some()
            || code == VALIDATION_INVALID_CODE
            || code == VALIDATION_PARSING_CODE;
        let code = if is_house {
            code
        } else {
            VALIDATION_INVALID_CODE.to_owned()
        };
        // The API's words point at `?budget=`; a tool names its budget as an argument.
        if code == VALIDATION_BUDGET_REQUIRED_CODE {
            let message = "Several budgets are open to you, or none: name one with the budget \
                           argument, from list_budgets";
            return Self::refused(&code, message);
        }
        let message = message.unwrap_or_else(|| "The arguments cannot be used".to_owned());
        let message = if WHOLE.contains(&field.as_str()) {
            message
        } else {
            format!("{field}: {message}")
        };
        Self::Refused { code, message }
    }
}
