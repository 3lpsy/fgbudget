use serde::{Deserialize, Serialize};

use super::Id;

/// `GET /assistant`: whether the chat is on and what this sign-in may do with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantInfo {
    pub enabled: bool,
    /// Its turns may file proposals; otherwise it only reads.
    pub can_propose: bool,
    pub model: Option<String>,
    pub max_message_chars: u32,
    pub max_turns: u32,
}

/// One conversation as the list shows it. Times are Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Id,
    pub title: String,
    pub turns: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantRole {
    Person,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepOutcome {
    Done,
    Refused,
    Failed,
    Unknown,
    Repeated,
    Limit,
}

impl StepOutcome {
    /// Whether the tool ran and answered.
    pub fn is_done(self) -> bool {
        self == Self::Done
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOutcome {
    Stopped,
    Answered,
    Cut,
    ToolLimit,
    Timeout,
    ModelUnavailable,
    ModelUnusable,
}

impl TurnOutcome {
    /// The words the page adds under an answer that did not end as asked.
    pub fn note(self) -> Option<&'static str> {
        match self {
            Self::Answered => None,
            Self::Stopped => Some("Stopped"),
            Self::Cut => Some("Cut short at the model's length limit"),
            Self::ToolLimit => Some("Stopped at the most lookups a turn may make"),
            Self::Timeout => Some("Ran out of time"),
            Self::ModelUnavailable => Some("The model did not answer"),
            Self::ModelUnusable => Some("The model's reply could not be used"),
        }
    }
}

/// One tool call the assistant made. Never the tool's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolStep {
    pub name: String,
    pub arguments: String,
    pub outcome: StepOutcome,
    pub summary: String,
    /// The proposal it filed, waiting on the Proposals page.
    pub proposal_id: Option<Id>,
}

/// One message: a person's or the assistant's `text`, or a tool `step`. Plain text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantMessage {
    pub id: i64,
    pub turn: u32,
    pub role: AssistantRole,
    pub text: Option<String>,
    pub step: Option<ToolStep>,
    pub ended: Option<TurnOutcome>,
    pub created_at: i64,
}

/// `GET /assistant/conversations/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationDetail {
    pub conversation: Conversation,
    pub messages: Vec<AssistantMessage>,
}

/// What one turn added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub conversation: Conversation,
    pub outcome: TurnOutcome,
    pub messages: Vec<AssistantMessage>,
}

/// The body of a message the person sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskInput {
    pub text: String,
}

/// Incremental events from a single turn. Only completed tool steps can name a pending proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnUpdate {
    Started(String),
    Text(String),
    Step(AssistantMessage),
}
