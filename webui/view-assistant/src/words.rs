use fgbudget_webui_model::{AssistantMessage, ConversationDetail, StepOutcome, ToolStep, Turn};

/// What the thread draws: one message, or the tool steps a turn took in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    Said(AssistantMessage),
    Steps { key: i64, steps: Vec<ToolStep> },
}

/// Folds each run of tool steps into one block, so a turn's lookups read as one line.
pub(crate) fn blocks(messages: &[AssistantMessage]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for message in messages {
        match (&message.step, out.last_mut()) {
            (Some(step), Some(Block::Steps { steps, .. })) => steps.push(step.clone()),
            (Some(step), _) => out.push(Block::Steps {
                key: message.id,
                steps: vec![step.clone()],
            }),
            (None, _) => out.push(Block::Said(message.clone())),
        }
    }
    out
}

/// The open conversation: what was read of it, then what the last turn added that the read
/// does not hold yet. A read or turn of another conversation counts for nothing.
pub(crate) fn merged(
    read: Option<&ConversationDetail>,
    turn: Option<&Turn>,
    open: &str,
) -> Vec<AssistantMessage> {
    let read = read.filter(|detail| detail.conversation.id == open);
    let mut messages = read
        .map(|detail| detail.messages.clone())
        .unwrap_or_default();
    let newest = messages.last().map_or(0, |message| message.id);
    if let Some(turn) = turn.filter(|turn| turn.conversation.id == open) {
        let added = turn.messages.iter().filter(|message| message.id > newest);
        messages.extend(added.cloned());
    }
    messages
}

/// The closed line of a turn's steps: how many and which tools.
pub(crate) fn steps_line(steps: &[ToolStep]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for step in steps {
        if !names.contains(&step.name.as_str()) {
            names.push(&step.name);
        }
    }
    let count = steps.len();
    let calls = if count == 1 {
        "tool call"
    } else {
        "tool calls"
    };
    format!("{count} {calls}: {}", names.join(", "))
}

/// The word beside a step that did not run as asked.
pub(crate) fn outcome_word(outcome: StepOutcome) -> Option<&'static str> {
    match outcome {
        StepOutcome::Done => None,
        StepOutcome::Refused => Some("refused"),
        StepOutcome::Failed => Some("failed"),
        StepOutcome::Unknown => Some("not offered"),
        StepOutcome::Repeated => Some("repeated"),
        StepOutcome::Limit => Some("over the limit"),
    }
}

/// The message to send, trimmed, or why it cannot go.
pub(crate) fn checked(draft: &str, most: u32) -> Result<String, String> {
    let text = draft.trim();
    if text.is_empty() {
        return Err("Write a message first".to_owned());
    }
    let count = text.chars().count();
    let most_chars = usize::try_from(most).unwrap_or(usize::MAX);
    if count > most_chars {
        return Err(format!(
            "A message is at most {most} characters; this one has {count}"
        ));
    }
    Ok(text.to_owned())
}

/// How much room is left, shown once a draft is near the limit.
pub(crate) fn room_line(draft: &str, most: u32) -> Option<String> {
    let count = u32::try_from(draft.trim().chars().count()).unwrap_or(u32::MAX);
    (count.saturating_mul(10) >= most.saturating_mul(8)).then(|| format!("{count} of {most}"))
}

/// The list's line under a title: how long and how recent.
pub(crate) fn meta_line(turns: u32, ago: &str) -> String {
    let word = if turns == 1 { "turn" } else { "turns" };
    format!("{turns} {word}, {ago}")
}
