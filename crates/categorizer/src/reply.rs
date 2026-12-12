use serde::Deserialize;

use crate::input::NONE;
use crate::sanitize::clean;
use crate::{CategorizerError, CategorySet, LineItem};

const MAX_REASON_CHARS: usize = 160;

/// What the model chose, after the id was checked against the request's categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// An id of the request's category list.
    Category(String),
    /// The model's own "no category fits".
    None,
    /// The model named an id that is not in the list. It is dropped, never trusted.
    Unrecognized,
}

/// The model's answer for one transaction. A suggestion, for a person or a threshold to accept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub choice: Choice,
    /// 0 to 100, the model's own estimate.
    pub confidence: u8,
    /// One line, cleaned for display. Model text: show it, never act on it.
    pub reason: String,
}

impl Suggestion {
    pub fn category_id(&self) -> Option<&str> {
        match &self.choice {
            Choice::Category(id) => Some(id),
            Choice::None | Choice::Unrecognized => None,
        }
    }
}

/// A receipt line with its label. Text and amount are the caller's own, copied, not parsed
/// from the reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabeledLine {
    pub text: String,
    pub amount_minor: i64,
    pub category_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSuggestion {
    category: String,
    confidence: i64,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChoices {
    choices: Vec<RawChoice>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChoice {
    id: String,
    category: String,
    confidence: i64,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSplit {
    lines: Vec<RawLine>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLine {
    line: usize,
    category: String,
}

/// The JSON of a reply: the text itself, or the inside of the one Markdown code fence around
/// all of it, which a server that ignores the schema often adds. Prose is not cut away, and
/// what is returned is still the model's: the caller validates it.
pub fn json_text(content: &str) -> &str {
    let text = content.trim();
    let fenced = text
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"));
    let Some(inside) = fenced else {
        return text;
    };
    // The opening fence may name the language.
    let inside = inside.trim_start();
    let json = inside
        .strip_prefix("json")
        .or_else(|| inside.strip_prefix("JSON"));
    json.unwrap_or(inside).trim()
}

/// The confidence is taken as written: a reply of 1 is one percent, never scaled up, so an
/// answer on a 0 to 1 scale reads as unsure and waits for a person.
pub(crate) fn suggestion(
    content: &str,
    categories: &CategorySet,
) -> Result<Suggestion, CategorizerError> {
    let raw: RawSuggestion = serde_json::from_str(json_text(content))
        .map_err(|_| CategorizerError::MalformedReply("not the requested JSON object"))?;
    judged(raw.category, raw.confidence, &raw.reason, categories).ok_or(
        CategorizerError::MalformedReply("confidence is not 0 to 100"),
    )
}

/// One answer per label, in the labels' order, out of the reply to a question about several
/// transactions. A label the reply skips, or gives a confidence outside 0 to 100, has no
/// answer; a label it does not know is ignored, and one named twice keeps its first answer.
pub(crate) fn suggestions(
    content: &str,
    categories: &CategorySet,
    labels: &[String],
) -> Result<Vec<Option<Suggestion>>, CategorizerError> {
    let raw: RawChoices = serde_json::from_str(json_text(content))
        .map_err(|_| CategorizerError::MalformedReply("not the requested JSON object"))?;
    let mut answers: Vec<Option<Suggestion>> = labels.iter().map(|_| None).collect();
    let mut is_seen = vec![false; labels.len()];
    for choice in raw.choices {
        let Some(index) = labels.iter().position(|label| *label == choice.id) else {
            continue;
        };
        if !std::mem::replace(&mut is_seen[index], true) {
            answers[index] = judged(
                choice.category,
                choice.confidence,
                &choice.reason,
                categories,
            );
        }
    }
    Ok(answers)
}

/// The model's fields as a suggestion, or `None` for a confidence that is not 0 to 100.
fn judged(
    category: String,
    confidence: i64,
    reason: &str,
    categories: &CategorySet,
) -> Option<Suggestion> {
    let confidence = u8::try_from(confidence)
        .ok()
        .filter(|confidence| *confidence <= 100)?;
    let choice = if category == NONE {
        Choice::None
    } else {
        checked(category, categories).map_or(Choice::Unrecognized, Choice::Category)
    };
    Some(Suggestion {
        choice,
        confidence,
        reason: clean(reason, MAX_REASON_CHARS),
    })
}

/// The caller's lines, each with the label the reply gives its number. A line the reply skips,
/// or labels with an unknown id, stays unlabeled; a number named twice keeps its first label.
pub(crate) fn labels(
    content: &str,
    categories: &CategorySet,
    lines: &[LineItem],
) -> Result<Vec<LabeledLine>, CategorizerError> {
    let raw: RawSplit = serde_json::from_str(json_text(content))
        .map_err(|_| CategorizerError::MalformedReply("not the requested JSON object"))?;
    let mut labeled: Vec<LabeledLine> = lines
        .iter()
        .map(|line| LabeledLine {
            text: line.text.clone(),
            amount_minor: line.amount_minor,
            category_id: None,
        })
        .collect();
    let mut is_seen = vec![false; lines.len()];
    for line in raw.lines {
        let Some(index) = line.line.checked_sub(1).filter(|i| *i < lines.len()) else {
            continue;
        };
        if !std::mem::replace(&mut is_seen[index], true) {
            labeled[index].category_id = checked(line.category, categories);
        }
    }
    Ok(labeled)
}

// The schema already limits the reply to the list; this holds when a server ignores the schema.
fn checked(id: String, categories: &CategorySet) -> Option<String> {
    categories.is_known(&id).then_some(id)
}
