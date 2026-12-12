use chrono::{DateTime, Utc};
use fgbudget_orm::assistant_message::Model;

use crate::ConversationError;

/// Who a message is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Person,
    Assistant,
    /// One tool call the assistant made and how it ended.
    Tool,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Assistant => "assistant",
            Self::Tool => "tool",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [Self::Person, Self::Assistant, Self::Tool]
            .into_iter()
            .find(|role| role.as_str() == value)
    }
}

/// A message to append. The caller bounds and cleans what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewMessage {
    pub role: Role,
    pub text: Option<String>,
    pub tool: Option<String>,
    pub arguments: Option<String>,
    pub outcome: Option<String>,
    pub summary: Option<String>,
    pub proposal_id: Option<String>,
}

impl NewMessage {
    pub fn text(role: Role, text: String) -> Self {
        Self {
            role,
            text: Some(text),
            tool: None,
            arguments: None,
            outcome: None,
            summary: None,
            proposal_id: None,
        }
    }
}

/// One stored message, in its conversation's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    pub turn: u32,
    pub role: Role,
    pub text: Option<String>,
    pub tool: Option<String>,
    pub arguments: Option<String>,
    pub outcome: Option<String>,
    pub summary: Option<String>,
    pub proposal_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<Model> for Message {
    type Error = ConversationError;

    fn try_from(row: Model) -> Result<Self, Self::Error> {
        let role = Role::parse(&row.role).ok_or(ConversationError::Invalid("unknown role"))?;
        Ok(Self {
            id: row.id,
            turn: u32::try_from(row.turn).unwrap_or(0),
            role,
            text: row.text,
            tool: row.tool,
            arguments: row.arguments,
            outcome: row.outcome,
            summary: row.summary,
            proposal_id: row.proposal_id,
            created_at: row.created_at,
        })
    }
}
