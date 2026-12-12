use crate::ChatMessage;

/// What stands in for a tool answer dropped to make room.
pub(crate) const DROPPED: &str = r#"{"error":{"code":"dropped","message":"This earlier answer was dropped to make room. Call the tool again if you still need it."}}"#;

/// One earlier turn as the model sees it again: what the person asked and what came back.
/// Its tool steps are not repeated: their answers would be stale and long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prior {
    pub asked: String,
    pub answered: Option<String>,
}

/// The conversation one turn sends, kept within a budget of characters.
pub(crate) struct Context {
    system: ChatMessage,
    prior: Vec<[ChatMessage; 2]>,
    current: Vec<ChatMessage>,
    max_chars: usize,
}

impl Context {
    /// A turn that did not answer is left out: two questions in a row read as one.
    pub(crate) fn new(system: String, prior: &[Prior], asked: &str, max_chars: usize) -> Self {
        let prior = prior
            .iter()
            .filter_map(|turn| {
                let answered = turn.answered.clone()?;
                Some([
                    ChatMessage::User(turn.asked.clone()),
                    ChatMessage::Assistant {
                        text: Some(answered),
                        calls: Vec::new(),
                    },
                ])
            })
            .collect();
        Self {
            system: ChatMessage::System(system),
            prior,
            current: vec![ChatMessage::User(asked.to_owned())],
            max_chars,
        }
    }

    pub(crate) fn push(&mut self, message: ChatMessage) {
        self.current.push(message);
    }

    /// The next request's messages: the instructions, as many earlier turns as fit, newest
    /// first, and this turn whole. When this turn alone is too long, its oldest tool answers
    /// are dropped first.
    pub(crate) fn messages(&self) -> Vec<ChatMessage> {
        let mut current = self.current.clone();
        let mut used = self.system.chars() + current.iter().map(ChatMessage::chars).sum::<usize>();
        for message in &mut current {
            if used <= self.max_chars {
                break;
            }
            if let ChatMessage::Tool { content, .. } = message
                && content.chars().count() > DROPPED.len()
            {
                used = used - content.chars().count() + DROPPED.len();
                *content = DROPPED.to_owned();
            }
        }
        let mut earlier = Vec::new();
        for pair in self.prior.iter().rev() {
            let cost: usize = pair.iter().map(ChatMessage::chars).sum();
            if used + cost > self.max_chars {
                break;
            }
            used += cost;
            earlier.push(pair.clone());
        }
        let mut messages = vec![self.system.clone()];
        messages.extend(earlier.into_iter().rev().flatten());
        messages.extend(current);
        messages
    }
}
