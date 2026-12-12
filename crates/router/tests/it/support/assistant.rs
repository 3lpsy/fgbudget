//! The assistant through the real router: a scripted model in place of the endpoint, which
//! answers each request with the next reply and keeps what it was sent. Nothing here is real.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use fgbudget_assistant::{
    Assistant, AssistantSettings, ChatMessage, ChatRequest, Finish, Limits, Model, ModelError,
    Reply, ToolCall,
};
use serde_json::Value;

use super::TestApp;

pub const START: &str = "/assistant/conversations";

/// One request as the model received it.
#[derive(Debug, Clone)]
pub struct Seen {
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<(String, Value)>,
}

#[derive(Default)]
pub struct Scripted {
    replies: Mutex<VecDeque<Result<Reply, ModelError>>>,
    seen: Mutex<Vec<Seen>>,
}

impl Scripted {
    pub fn new(replies: Vec<Result<Reply, ModelError>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            seen: Mutex::default(),
        })
    }

    /// More replies after the ones not yet used.
    pub fn then(&self, replies: Vec<Result<Reply, ModelError>>) {
        self.replies.lock().unwrap().extend(replies);
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Model for Scripted {
    async fn chat(&self, request: ChatRequest<'_>) -> Result<Reply, ModelError> {
        let tools = request.tools.iter();
        let tools = tools.map(|tool| (tool.name.clone(), tool.parameters.clone()));
        self.seen.lock().unwrap().push(Seen {
            messages: request.messages.to_vec(),
            tools: tools.collect(),
        });
        let next = self.replies.lock().unwrap().pop_front();
        next.unwrap_or_else(|| says("Nothing more was scripted."))
    }
}

pub fn says(text: &str) -> Result<Reply, ModelError> {
    Ok(Reply {
        text: Some(text.to_owned()),
        calls: Vec::new(),
        finish: Finish::Stop,
    })
}

pub fn calls(name: &str, arguments: Value) -> Result<Reply, ModelError> {
    Ok(Reply {
        text: None,
        calls: vec![ToolCall {
            id: "call-1".to_owned(),
            name: name.to_owned(),
            arguments: arguments.to_string(),
        }],
        finish: Finish::ToolCalls,
    })
}

/// The defaults the configuration gives, proposing allowed.
pub fn settings() -> AssistantSettings {
    AssistantSettings {
        model_name: "local-large".to_owned(),
        limits: Limits {
            max_tool_calls: 8,
            max_input_chars: 48_000,
            turn_timeout: Duration::from_secs(30),
        },
        allow_proposals: true,
        max_turns: 40,
        max_message_chars: 2_000,
        daily_turns: 200,
        retention_days: 30,
        concurrency: 2,
    }
}

impl TestApp {
    /// The same server with the assistant on, asking this model.
    pub fn set_assistant(&mut self, model: Arc<dyn Model>, settings: AssistantSettings) {
        let assistant = Arc::new(Assistant::new(model, settings));
        self.state = self.state.clone().with_assistant(assistant);
        self.router = super::router(&self.state);
    }
}

/// The text of every tool message the model was sent.
pub fn tool_answers(seen: &[Seen]) -> Vec<String> {
    let messages = seen.iter().flat_map(|request| request.messages.iter());
    let answers = messages.filter_map(|message| match message {
        ChatMessage::Tool { content, .. } => Some(content.clone()),
        _ => None,
    });
    answers.collect()
}
