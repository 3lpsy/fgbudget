use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::{
    ChatMessage, ChatRequest, Finish, Journal, Model, ModelError, Reply, Step, ToolAnswer,
    ToolCall, ToolChoice, ToolClass, ToolSpec, Toolbox,
};

/// What the model was sent, one request at a time.
#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<String>,
    pub choice: ToolChoice,
}

/// Answers each request with the next scripted reply, and remembers what it was sent.
pub(super) struct Scripted {
    replies: Mutex<Vec<Result<Reply, ModelError>>>,
    pub seen: Mutex<Vec<Seen>>,
    pub delay: Duration,
}

impl Scripted {
    pub fn new(replies: Vec<Result<Reply, ModelError>>) -> Self {
        let mut replies = replies;
        replies.reverse();
        Self {
            replies: Mutex::new(replies),
            seen: Mutex::new(Vec::new()),
            delay: Duration::ZERO,
        }
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Model for Scripted {
    async fn chat(&self, request: ChatRequest<'_>) -> Result<Reply, ModelError> {
        self.seen.lock().unwrap().push(Seen {
            messages: request.messages.to_vec(),
            tools: request.tools.iter().map(|tool| tool.name.clone()).collect(),
            choice: request.choice,
        });
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        let next = self.replies.lock().unwrap().pop();
        next.unwrap_or_else(|| Ok(says("Out of script.")))
    }
}

pub(super) fn says(text: &str) -> Reply {
    Reply {
        text: Some(text.to_owned()),
        calls: Vec::new(),
        finish: Finish::Stop,
    }
}

pub(super) fn calls(calls: &[(&str, &str)]) -> Reply {
    Reply {
        text: None,
        calls: calls
            .iter()
            .enumerate()
            .map(|(index, (name, arguments))| ToolCall {
                id: format!("call-{index}"),
                name: (*name).to_owned(),
                arguments: (*arguments).to_owned(),
            })
            .collect(),
        finish: Finish::ToolCalls,
    }
}

fn spec(name: &str, class: ToolClass) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: format!("The invented {name}."),
        parameters: json!({"type": "object", "properties": {}, "additionalProperties": true}),
        class,
    }
}

/// Read tools always; the propose tool only when proposing is allowed.
pub(super) struct Tools {
    specs: Vec<ToolSpec>,
    pub called: Mutex<Vec<(String, Value)>>,
    /// What `list_payees` answers.
    pub payees: Value,
}

impl Tools {
    pub fn new(can_propose: bool) -> Self {
        let mut specs = vec![
            spec("list_accounts", ToolClass::Read),
            spec("list_payees", ToolClass::Read),
        ];
        if can_propose {
            specs.push(spec("propose_set_category", ToolClass::Propose));
        }
        Self {
            specs,
            called: Mutex::new(Vec::new()),
            payees: json!({"payees": [{"id": "payee-1", "name": "Corner Bakery"}]}),
        }
    }

    pub fn called(&self) -> Vec<String> {
        let called = self.called.lock().unwrap();
        called.iter().map(|(name, _)| name.clone()).collect()
    }
}

#[async_trait]
impl Toolbox for Tools {
    fn tools(&self) -> &[ToolSpec] {
        &self.specs
    }

    async fn call(&self, name: &str, arguments: Value) -> ToolAnswer {
        self.called
            .lock()
            .unwrap()
            .push((name.to_owned(), arguments));
        match name {
            "list_accounts" => ToolAnswer::Done(json!({
                "accounts": [{"id": "acct-1", "name": "Everyday", "balance": 12_345}],
            })),
            "list_payees" => ToolAnswer::Done(self.payees.clone()),
            "propose_set_category" => ToolAnswer::Done(json!({
                "id": "0b8f6c2e-1d3a-4c5b-9e7f-112233445566",
                "kind": "set_category",
                "preview": {"summary": "Set category to Groceries on 2 transactions"},
            })),
            _ => ToolAnswer::Refused {
                code: "invalid".to_owned(),
                message: "unexpected".to_owned(),
            },
        }
    }
}

/// Keeps every step it is handed.
#[derive(Default)]
pub(super) struct Kept {
    pub steps: Mutex<Vec<Step>>,
}

impl Kept {
    pub fn steps(&self) -> Vec<Step> {
        self.steps.lock().unwrap().clone()
    }
}

#[async_trait]
impl Journal for Kept {
    async fn step(&self, step: &Step) {
        self.steps.lock().unwrap().push(step.clone());
    }
}
