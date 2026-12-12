use fgbudget_assistant::{Outcome, Prior, StepOutcome};
use fgbudget_conversations::{Conversation, ConversationError, Message, Role};
use fgbudget_wire::{
    AssistantMessageData, AssistantRole, ConversationData, ToolStepData, ToolStepOutcome,
    TurnOutcome,
};
use fgbudget_wire_meta::ApiError;

/// A store failure: a malformed id is the caller's, a full conversation the state's.
pub(crate) fn store_error(error: ConversationError) -> ApiError {
    match error {
        ConversationError::Invalid(why) => ApiError::invalid(why),
        ConversationError::Full(_) => ApiError::conflict(error.to_string()),
        ConversationError::Db(error) => error.into(),
    }
}

pub(crate) fn not_found() -> ApiError {
    ApiError::not_found("Conversation not found")
}

pub(crate) fn conversation_data(row: &Conversation) -> ConversationData {
    ConversationData {
        id: row.id.clone(),
        title: row.title.clone(),
        turns: u32::try_from(row.turns).unwrap_or(0),
        created_at: row.created_at.timestamp(),
        updated_at: row.updated_at.timestamp(),
    }
}

pub(crate) fn turn_outcome(outcome: Outcome) -> TurnOutcome {
    match outcome {
        Outcome::Answered => TurnOutcome::Answered,
        Outcome::Stopped => TurnOutcome::Stopped,
        Outcome::Cut => TurnOutcome::Cut,
        Outcome::ToolLimit => TurnOutcome::ToolLimit,
        Outcome::Timeout => TurnOutcome::Timeout,
        Outcome::ModelUnavailable => TurnOutcome::ModelUnavailable,
        Outcome::ModelUnusable => TurnOutcome::ModelUnusable,
    }
}

fn step_outcome(outcome: StepOutcome) -> ToolStepOutcome {
    match outcome {
        StepOutcome::Done => ToolStepOutcome::Done,
        StepOutcome::Refused => ToolStepOutcome::Refused,
        StepOutcome::Failed => ToolStepOutcome::Failed,
        StepOutcome::Unknown => ToolStepOutcome::Unknown,
        StepOutcome::Repeated => ToolStepOutcome::Repeated,
        StepOutcome::Limit => ToolStepOutcome::Limit,
    }
}

fn step(message: &Message) -> Option<ToolStepData> {
    let outcome = StepOutcome::parse(message.outcome.as_deref()?)?;
    Some(ToolStepData {
        name: message.tool.clone()?,
        arguments: message.arguments.clone().unwrap_or_default(),
        outcome: step_outcome(outcome),
        summary: message.summary.clone().unwrap_or_default(),
        proposal_id: message.proposal_id.clone(),
    })
}

pub(crate) fn message_data(message: &Message) -> AssistantMessageData {
    let (role, step, ended) = match message.role {
        Role::Person => (AssistantRole::Person, None, None),
        Role::Tool => (AssistantRole::Tool, step(message), None),
        Role::Assistant => {
            let ended = message.outcome.as_deref().and_then(Outcome::parse);
            (AssistantRole::Assistant, None, ended.map(turn_outcome))
        }
    };
    AssistantMessageData {
        id: message.id,
        turn: message.turn,
        role,
        text: message.text.clone(),
        step,
        ended,
        created_at: message.created_at.timestamp(),
    }
}

/// The earlier turns as the model sees them again: what was asked and the answer, when the
/// turn ended with one of the model's own.
pub(crate) fn prior(messages: &[Message]) -> Vec<Prior> {
    let mut turns: Vec<Prior> = Vec::new();
    let mut current: Option<u32> = None;
    for message in messages {
        match message.role {
            Role::Person => {
                current = Some(message.turn);
                turns.push(Prior {
                    asked: message.text.clone().unwrap_or_default(),
                    answered: None,
                });
            }
            Role::Assistant if current == Some(message.turn) => {
                let is_own = message
                    .outcome
                    .as_deref()
                    .and_then(Outcome::parse)
                    .is_some_and(|outcome| {
                        matches!(
                            outcome,
                            Outcome::Answered | Outcome::Cut | Outcome::ToolLimit
                        )
                    });
                if let Some(last) = turns.last_mut().filter(|_| is_own) {
                    last.answered = message.text.clone();
                }
            }
            _ => {}
        }
    }
    turns
}
