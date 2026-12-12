use serde::Deserialize;
use serde_json::Value;

use super::ModelError;
use crate::{Finish, Reply, ToolCall};

/// More calls than this in one reply are not read: a turn could not run them anyway.
const MAX_CALLS: usize = 32;
const MAX_NAME_BYTES: usize = 128;
const MAX_ID_BYTES: usize = 128;

#[derive(Deserialize)]
struct Completion {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    finish_reason: Option<String>,
    message: Said,
}

// `reasoning_content` is never read: an answer comes from `content` alone.
#[derive(Deserialize)]
struct Said {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<RawCall>>,
}

#[derive(Deserialize)]
struct RawCall {
    #[serde(default)]
    id: Option<String>,
    function: RawFunction,
}

#[derive(Deserialize)]
struct RawFunction {
    name: String,
    /// A JSON string as OpenAI sends it; some servers send the object itself.
    #[serde(default)]
    arguments: Value,
}

fn is_plain(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}

/// Reads one chat completions answer. An id the model gave that is not plain is replaced,
/// so it can be echoed back safely; arguments stay as written for the turn to judge.
pub(crate) fn read(bytes: &[u8]) -> Result<Reply, ModelError> {
    let unusable = |why: &str| ModelError::Unusable(why.to_owned());
    let completion: Completion =
        serde_json::from_slice(bytes).map_err(|_| unusable("not a chat completion"))?;
    let choice = completion
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| unusable("no choice"))?;
    let finish = match choice.finish_reason.as_deref() {
        Some("stop") => Finish::Stop,
        Some("tool_calls") => Finish::ToolCalls,
        Some("length") => Finish::Length,
        _ => Finish::Other,
    };
    let text = choice
        .message
        .content
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    let raw = choice.message.tool_calls.unwrap_or_default();
    let calls = raw
        .into_iter()
        .take(MAX_CALLS)
        .enumerate()
        .map(|(index, call)| ToolCall {
            id: call
                .id
                .filter(|id| is_plain(id, MAX_ID_BYTES))
                .unwrap_or_else(|| format!("call_{index}")),
            name: call.function.name.chars().take(MAX_NAME_BYTES).collect(),
            arguments: match call.function.arguments {
                Value::String(text) => text,
                Value::Null => "{}".to_owned(),
                other => other.to_string(),
            },
        })
        .collect();
    Ok(Reply {
        text,
        calls,
        finish,
    })
}
