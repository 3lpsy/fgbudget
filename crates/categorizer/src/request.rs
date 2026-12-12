use serde_json::{Value, json};

use crate::input::NONE;
use crate::{CategorySet, Settings};

/// One question: fixed instructions, the data, and the JSON schema the answer must follow.
pub(crate) struct Question<'a> {
    pub system: &'a str,
    pub user: &'a str,
    /// Tokens the answer itself may take, before any reasoning allowance.
    pub answer_tokens: u32,
    pub schema_name: &'a str,
    /// How many things the question is about, for its span.
    pub items: usize,
    pub schema: Value,
}

/// The chat completions body. Temperature 0 and a fixed schema: the same question gets the
/// same answer, and the server's grammar cannot produce an id outside the list.
pub(crate) fn body(
    settings: &Settings,
    question: &Question<'_>,
    max_tokens: u32,
    is_thinking: bool,
) -> Value {
    let mut body = json!({
        "model": settings.model,
        "messages": [
            {"role": "system", "content": question.system},
            {"role": "user", "content": question.user},
        ],
        "temperature": 0,
        "max_tokens": max_tokens,
        "stream": false,
        "response_format": {
            "type": "json_schema",
            "json_schema": {
                "name": question.schema_name,
                "strict": true,
                "schema": question.schema,
            },
        },
    });
    // A reasoning model spends the whole budget before its answer unless its template is told.
    if !is_thinking {
        body["chat_template_kwargs"] = json!({"enable_thinking": false});
    }
    body
}

/// One category, a confidence and a reason.
pub(crate) fn choice_schema(categories: &CategorySet) -> Value {
    json!({
        "type": "object",
        "properties": {
            "category": {"type": "string", "enum": allowed(categories)},
            "confidence": {"type": "integer", "minimum": 0, "maximum": 100},
            "reason": {"type": "string", "maxLength": 160},
        },
        "required": ["category", "confidence", "reason"],
        "additionalProperties": false,
    })
}

/// A category for each of `lines` receipt lines, by 1-based line number.
pub(crate) fn split_schema(categories: &CategorySet, lines: usize) -> Value {
    json!({
        "type": "object",
        "properties": {
            "lines": {
                "type": "array",
                "minItems": lines,
                "maxItems": lines,
                "items": {
                    "type": "object",
                    "properties": {
                        "line": {"type": "integer", "minimum": 1, "maximum": lines},
                        "category": {"type": "string", "enum": allowed(categories)},
                    },
                    "required": ["line", "category"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["lines"],
        "additionalProperties": false,
    })
}

// Built from the caller's categories alone; transaction text has no way in.
fn allowed(categories: &CategorySet) -> Vec<&str> {
    categories
        .iter()
        .map(|category| category.id.as_str())
        .chain([NONE])
        .collect()
}

/// A category, a confidence and a reason for each of the labeled transactions of one question.
pub(crate) fn choices_schema(categories: &CategorySet, labels: &[String]) -> Value {
    json!({
        "type": "object",
        "properties": {
            "choices": {
                "type": "array",
                "minItems": labels.len(),
                "maxItems": labels.len(),
                "items": {
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "enum": labels},
                        "category": {"type": "string", "enum": allowed(categories)},
                        "confidence": {"type": "integer", "minimum": 0, "maximum": 100},
                        "reason": {"type": "string", "maxLength": 160},
                    },
                    "required": ["id", "category", "confidence", "reason"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["choices"],
        "additionalProperties": false,
    })
}
