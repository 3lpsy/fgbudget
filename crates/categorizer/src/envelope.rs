use serde::Deserialize;

use crate::CategorizerError;
use crate::reply::json_text;
use crate::shape::shape;

#[derive(Deserialize)]
struct Completion {
    choices: Vec<CompletionChoice>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct CompletionChoice {
    #[serde(default)]
    finish_reason: Option<String>,
    message: Message,
}

// `reasoning_content` is only ever looked at for being there: an answer is never read from it.
#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    completion_tokens: Option<u64>,
}

/// What a reply says about itself, for the log. None of it is the model's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Facts {
    /// `stop`, `length`, `other` or `missing`.
    pub finish_reason: &'static str,
    pub completion_tokens: Option<u64>,
    pub has_reasoning: bool,
    /// The budget of the request this answers.
    pub max_tokens: u32,
}

/// The class of a refusal, as the counts of a run name it.
fn class(problem: &CategorizerError) -> &'static str {
    match problem {
        CategorizerError::MalformedReply(_) => "malformed",
        CategorizerError::TruncatedReply { .. } => "truncated",
        _ => "other",
    }
}

impl Facts {
    /// One line a refused reply, at debug: whoever asked counts them and warns once. `text`
    /// is logged as its outline only.
    fn refused(&self, problem: &CategorizerError, text: &str) {
        tracing::debug!(
            reason = class(problem),
            problem = %problem,
            finish_reason = self.finish_reason,
            completion_tokens = self.completion_tokens,
            has_reasoning = self.has_reasoning,
            max_tokens = self.max_tokens,
            reply_chars = text.chars().count(),
            reply_shape = %shape(text),
            "the categorizer's reply was unusable"
        );
    }
}

/// The first choice's message text of a chat completions answer, with what the reply says
/// about itself.
#[derive(Debug)]
pub(crate) struct Answer {
    pub text: String,
    pub facts: Facts,
}

impl Answer {
    /// Logs why the text was refused, with the reply's facts and the text's outline.
    pub(crate) fn refused(&self, problem: &CategorizerError) {
        self.facts.refused(problem, &self.text);
    }
}

/// Reads the answer to a request of `max_tokens`. A reply cut at the token limit before its
/// JSON was whole is `TruncatedReply`, whatever its reasoning text holds.
pub(crate) fn read(body: &[u8], max_tokens: u32) -> Result<Answer, CategorizerError> {
    let completion: Completion = serde_json::from_slice(body).map_err(|_| {
        let problem = CategorizerError::MalformedReply("not a chat completion");
        let text = String::from_utf8_lossy(body);
        tracing::debug!(
            reason = class(&problem),
            problem = %problem,
            reply_chars = text.chars().count(),
            reply_shape = %shape(&text),
            "the categorizer's reply was unusable"
        );
        problem
    })?;
    let completion_tokens = completion.usage.and_then(|usage| usage.completion_tokens);
    let choice = completion
        .choices
        .into_iter()
        .next()
        .ok_or(CategorizerError::MalformedReply("no message content"))?;
    let has_reasoning = choice
        .message
        .reasoning_content
        .is_some_and(|text| !text.trim().is_empty());
    let facts = Facts {
        finish_reason: match choice.finish_reason.as_deref() {
            Some("stop") => "stop",
            Some("length") => "length",
            Some(_) => "other",
            None => "missing",
        },
        completion_tokens,
        has_reasoning,
        max_tokens,
    };
    let is_cut = facts.finish_reason == "length";
    let cut = CategorizerError::TruncatedReply {
        reasoning: has_reasoning,
    };
    let Some(text) = choice.message.content else {
        let none = CategorizerError::MalformedReply("no message content");
        let problem = if is_cut { cut } else { none };
        facts.refused(&problem, "");
        return Err(problem);
    };
    if !is_cut || is_whole_json(&text) {
        return Ok(Answer { text, facts });
    }
    facts.refused(&cut, &text);
    Err(cut)
}

// A reply that reached the limit with its last token is still an answer.
fn is_whole_json(text: &str) -> bool {
    serde_json::from_str::<serde::de::IgnoredAny>(json_text(text)).is_ok()
}
