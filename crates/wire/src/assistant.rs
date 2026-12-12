use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::checks::{check_text, done};
use crate::validate::invalid;

/// The longest message any deployment accepts; `assistant.max_message_chars` is the one in force.
pub const ASSISTANT_MESSAGE_HARD_MAX: usize = 20_000;

/// `GET /assistant`: whether it is on, and what a person may do with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantData {
    pub enabled: bool,
    /// The chat may file proposals: the assistant allows it, proposals are on and the caller
    /// is not a read-only key.
    pub can_propose: bool,
    /// The model's name as the settings give it; null while off.
    pub model: Option<String>,
    pub max_message_chars: u32,
    /// Turns one conversation holds.
    pub max_turns: u32,
}

impl ResponsableData for AssistantData {}

/// `POST /assistant/conversations` and `POST /assistant/conversations/{id}/turns`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistantAskData {
    pub text: String,
}

impl Validate for AssistantAskData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if self.text.trim().is_empty() {
            errors.add("text", invalid("Write a message"));
        }
        check_text(&mut errors, "text", &self.text, ASSISTANT_MESSAGE_HARD_MAX);
        done(errors)
    }
}

/// One conversation as a list shows it. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationData {
    pub id: String,
    /// The first message, on one line.
    pub title: String,
    pub turns: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ResponsableData for ConversationData {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantRole {
    Person,
    Assistant,
    /// One tool call the assistant made: never the tool's answer.
    Tool,
}

/// How one tool call went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolStepOutcome {
    Done,
    Refused,
    Failed,
    /// A tool this chat does not offer; nothing ran.
    Unknown,
    /// The same call again in one turn; nothing ran.
    Repeated,
    /// Past the turn's tool calls; nothing ran.
    Limit,
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOutcome {
    Stopped,
    Answered,
    /// The answer reached the model's token limit.
    Cut,
    ToolLimit,
    Timeout,
    ModelUnavailable,
    ModelUnusable,
}

/// One tool call the assistant made, as the person is shown it: never the tool's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStepData {
    pub name: String,
    /// The call's arguments as JSON text.
    pub arguments: String,
    pub outcome: ToolStepOutcome,
    /// One line: a count, the proposal's sentence or why it was refused.
    pub summary: String,
    /// The proposal it filed, pending on the Proposals page.
    pub proposal_id: Option<String>,
}

/// One message of a conversation. A person's and the assistant's carry `text`, a tool step
/// `step`, the assistant's answer how its turn `ended`. All of it is text, never markup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantMessageData {
    pub id: i64,
    pub turn: u32,
    pub role: AssistantRole,
    pub text: Option<String>,
    pub step: Option<ToolStepData>,
    pub ended: Option<TurnOutcome>,
    pub created_at: i64,
}

/// `GET /assistant/conversations/{id}`: the conversation and every message, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationDetailData {
    pub conversation: ConversationData,
    pub messages: Vec<AssistantMessageData>,
}

impl ResponsableData for ConversationDetailData {}

/// What one turn added: the person's message, the steps and the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnData {
    pub conversation: ConversationData,
    pub outcome: TurnOutcome,
    pub messages: Vec<AssistantMessageData>,
}

impl ResponsableData for TurnData {}
