use async_trait::async_trait;
use serde_json::Value;

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Answered,
    Stopped,
    /// The answer stopped at the token limit; what came is kept.
    Cut,
    /// The tool calls ran out and the model answered without more.
    ToolLimit,
    /// The turn's time ran out.
    Timeout,
    ModelUnavailable,
    ModelUnusable,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Answered => "answered",
            Self::Cut => "cut",
            Self::ToolLimit => "tool_limit",
            Self::Timeout => "timeout",
            Self::ModelUnavailable => "model_unavailable",
            Self::ModelUnusable => "model_unusable",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Answered,
            Self::Stopped,
            Self::Cut,
            Self::ToolLimit,
            Self::Timeout,
            Self::ModelUnavailable,
            Self::ModelUnusable,
        ]
        .into_iter()
        .find(|outcome| outcome.as_str() == value)
    }
}

/// How one tool step ended, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    Done,
    Refused,
    Failed,
    /// The model named a tool it was not offered.
    Unknown,
    /// The same call again in one turn; not run twice.
    Repeated,
    /// Past the turn's tool calls; not run.
    Limit,
}

impl StepOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Refused => "refused",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
            Self::Repeated => "repeated",
            Self::Limit => "limit",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Self::Done,
            Self::Refused,
            Self::Failed,
            Self::Unknown,
            Self::Repeated,
            Self::Limit,
        ]
        .into_iter()
        .find(|outcome| outcome.as_str() == value)
    }
}

/// One tool step of a turn, as the person is shown it: never the tool's answer itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub tool: String,
    /// The arguments as the tool was called with them, or as the model wrote them.
    pub arguments: Value,
    pub outcome: StepOutcome,
    /// A count, the proposal's sentence, or the refusal's words.
    pub summary: String,
    pub proposal_id: Option<String>,
}

/// Where a turn's steps are kept as they happen, so a turn cut short keeps what it did.
#[async_trait]
pub trait Journal: Send + Sync {
    async fn step(&self, step: &Step);
    fn is_streaming(&self) -> bool {
        false
    }
    async fn delta(&self, _text: &str) {}
    async fn stopped(&self) {
        std::future::pending::<()>().await;
    }
    fn is_stopped(&self) -> bool {
        false
    }
}
