use fgbudget_categorizer::clean;
use serde_json::{Map, Value, json};

use crate::{StepOutcome, ToolAnswer, ToolClass};

// A string in a tool answer longer than this is cut: notes and mail are the long ones.
const MAX_STRING_CHARS: usize = 2_000;
const MAX_SUMMARY_CHARS: usize = 200;

/// Every string in an answer cleaned: control and invisible characters gone, runs of space
/// collapsed, long ones cut. The structure, the numbers and the keys stay.
fn cleaned(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(clean(&text, MAX_STRING_CHARS)),
        Value::Array(items) => Value::Array(items.into_iter().map(cleaned).collect()),
        Value::Object(map) => {
            let map: Map<String, Value> = map
                .into_iter()
                .map(|(key, value)| (clean(&key, 128), cleaned(value)))
                .collect();
            Value::Object(map)
        }
        other => other,
    }
}

pub(crate) fn refusal(code: &str, message: &str) -> String {
    json!({"error": {"code": clean(code, 64), "message": clean(message, 500)}}).to_string()
}

/// What the model is sent for an answer: JSON in a tool message, so no value can end its
/// string or start a message of its own. `None`: the answer is longer than `max_chars`.
pub(crate) fn content(answer: &ToolAnswer, max_chars: usize) -> Option<String> {
    match answer {
        ToolAnswer::Done(value) => {
            let text = cleaned(value.clone()).to_string();
            (text.chars().count() <= max_chars).then_some(text)
        }
        ToolAnswer::Refused { code, message } => Some(refusal(code, message)),
        ToolAnswer::Failed => Some(refusal(
            "failed",
            "The tool failed on the server. Do not call it again in this turn.",
        )),
    }
}

/// How a step reads to the person: its outcome, one line, and the proposal it filed.
pub(crate) fn summary(
    class: ToolClass,
    answer: &ToolAnswer,
) -> (StepOutcome, String, Option<String>) {
    match answer {
        ToolAnswer::Done(value) if class == ToolClass::Propose => {
            let id = value.get("id").and_then(Value::as_str).map(str::to_owned);
            let said = value
                .pointer("/preview/summary")
                .and_then(Value::as_str)
                .unwrap_or("A proposal was filed");
            (StepOutcome::Done, clean(said, MAX_SUMMARY_CHARS), id)
        }
        ToolAnswer::Done(value) => (StepOutcome::Done, counted(value), None),
        ToolAnswer::Refused { message, .. } => (
            StepOutcome::Refused,
            clean(message, MAX_SUMMARY_CHARS),
            None,
        ),
        ToolAnswer::Failed => (StepOutcome::Failed, "Failed on the server".to_owned(), None),
    }
}

// The first list in the answer, counted: `25 items, more follow`.
fn counted(value: &Value) -> String {
    let Some(map) = value.as_object() else {
        return "Answered".to_owned();
    };
    let Some((name, Value::Array(items))) = map.iter().find(|(_, value)| value.is_array()) else {
        return "Answered".to_owned();
    };
    let more = map.get("next").is_some_and(|next| !next.is_null());
    let name = clean(name, 40).replace('_', " ");
    let line = format!("{} {name}", items.len());
    if more {
        format!("{line}, more follow")
    } else {
        line
    }
}
