/// One tool call the model asked for: its id in the reply, the name and the arguments as
/// the model wrote them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// One message of the conversation the model is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatMessage {
    /// Fixed instructions. Nothing from a budget or a person is ever in one.
    System(String),
    User(String),
    Assistant {
        text: Option<String>,
        calls: Vec<ToolCall>,
    },
    /// A tool's answer, as JSON, to the call of that id.
    Tool {
        call_id: String,
        content: String,
    },
}

impl ChatMessage {
    /// What the message costs of a request's character budget.
    pub fn chars(&self) -> usize {
        match self {
            Self::System(text) | Self::User(text) => text.chars().count(),
            Self::Assistant { text, calls } => {
                let said = text.as_deref().map_or(0, |text| text.chars().count());
                let asked: usize = calls
                    .iter()
                    .map(|call| call.name.len() + call.arguments.chars().count())
                    .sum();
                said + asked
            }
            Self::Tool { content, .. } => content.chars().count(),
        }
    }
}

/// Whether the model may call tools in this request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolChoice {
    Auto,
    /// The last request of a turn: the model must answer.
    None,
}

/// How the model's reply ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    Stop,
    ToolCalls,
    /// Cut at the token limit.
    Length,
    Other,
}

/// What the model answered: text, tool calls, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: Option<String>,
    pub calls: Vec<ToolCall>,
    pub finish: Finish,
}
