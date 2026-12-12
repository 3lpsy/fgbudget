use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use serde_json::{Value, json};

#[derive(Default)]
struct Model {
    /// The message content answered per JSON schema name of the request.
    replies: HashMap<String, String>,
    failure: Option<u16>,
    /// A status answered to every request whose body holds the text.
    failure_for: Option<(String, u16)>,
    /// How many of the next replies per schema name are not the requested JSON.
    garbled: HashMap<String, usize>,
    /// How many of the next replies per schema name run out of tokens while reasoning.
    truncated: HashMap<String, usize>,
    /// How long every request waits before it is answered.
    stall: Option<Duration>,
    calls: Vec<String>,
    last_user_message: Option<String>,
}

type Shared = Arc<Mutex<Model>>;

/// An OpenAI-compatible chat completions endpoint on loopback. It answers by the name of
/// the request's JSON schema: `category_choice`, `category_choices`, `receipt_split` or
/// `mail_reading`.
pub struct FakeModel {
    address: SocketAddr,
    shared: Shared,
}

async fn complete(State(shared): State<Shared>, body: String) -> (StatusCode, String) {
    let request: Value = serde_json::from_str(&body).unwrap();
    let schema = request["response_format"]["json_schema"]["name"]
        .as_str()
        .unwrap_or_default();
    let stall = shared.lock().unwrap().stall;
    if let Some(stall) = stall {
        tokio::time::sleep(stall).await;
    }
    let mut model = shared.lock().unwrap();
    model.calls.push(schema.to_owned());
    model.last_user_message = request["messages"].as_array().and_then(|messages| {
        messages
            .iter()
            .find(|message| message["role"] == "user")
            .and_then(|message| message["content"].as_str())
            .map(str::to_owned)
    });
    if let Some(status) = model.failure {
        return (StatusCode::from_u16(status).unwrap(), String::new());
    }
    if let Some((text, status)) = &model.failure_for
        && body.contains(text.as_str())
    {
        return (StatusCode::from_u16(*status).unwrap(), String::new());
    }
    let is_truncated = is_next(&mut model.truncated, schema);
    if is_truncated && model.replies.contains_key(schema) {
        return (StatusCode::OK, out_of_tokens(&request));
    }
    let is_garbled = is_next(&mut model.garbled, schema);
    let content = match model.replies.get(schema) {
        Some(_) if is_garbled => "Sure! Here is the category you asked for.".to_owned(),
        Some(content) => content.clone(),
        None => match echoed(&model, schema, &request) {
            Some(content) => content,
            None => return (StatusCode::NOT_FOUND, String::new()),
        },
    };
    let answer = json!({
        "id": "cmpl-1",
        "choices": [{"index": 0, "finish_reason": "stop",
                     "message": {"role": "assistant", "content": content}}],
    });
    (StatusCode::OK, answer.to_string())
}

/// A question about several transactions (`category_choices`) with no reply of its own gets
/// the `category_choice` reply once for every id the request's schema allows.
fn echoed(model: &Model, schema: &str, request: &Value) -> Option<String> {
    if schema != "category_choices" {
        return None;
    }
    let single: Value = serde_json::from_str(model.replies.get("category_choice")?).ok()?;
    let ids = request["response_format"]["json_schema"]["schema"]["properties"]["choices"]["items"]
        ["properties"]["id"]["enum"]
        .as_array()?;
    let choices: Vec<Value> = ids
        .iter()
        .map(|id| {
            let mut choice = single.clone();
            choice["id"] = id.clone();
            choice
        })
        .collect();
    Some(json!({ "choices": choices }).to_string())
}

/// Whether one of the counted replies for this schema name is still due, and takes it.
fn is_next(counts: &mut HashMap<String, usize>, schema: &str) -> bool {
    counts.get_mut(schema).is_some_and(|left| {
        let is_left = *left > 0;
        *left = left.saturating_sub(1);
        is_left
    })
}

/// What a reasoning model answers when its budget ends before its answer begins.
fn out_of_tokens(request: &Value) -> String {
    let spent = request["max_tokens"].as_u64().unwrap_or_default();
    json!({
        "id": "cmpl-1",
        "choices": [{"index": 0, "finish_reason": "length",
                     "message": {"role": "assistant", "content": "",
                                 "reasoning_content": "The payee looks like a shop, so"}}],
        "usage": {"completion_tokens": spent, "prompt_tokens": 400, "total_tokens": 400 + spent},
    })
    .to_string()
}

impl FakeModel {
    pub async fn start() -> Self {
        let shared = Shared::default();
        let app = Router::new()
            .route("/v1/chat/completions", post(complete))
            .with_state(shared.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { address, shared }
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }

    /// What the model says to every request with this schema name.
    pub fn reply(&self, schema: &str, content: Value) {
        self.shared
            .lock()
            .unwrap()
            .replies
            .insert(schema.to_owned(), content.to_string());
    }

    /// Makes the next `times` replies to this schema name prose instead of JSON.
    pub fn garble(&self, schema: &str, times: usize) {
        self.shared
            .lock()
            .unwrap()
            .garbled
            .insert(schema.to_owned(), times);
    }

    /// Makes the next `times` replies to this schema name end at the token limit, empty.
    pub fn truncate(&self, schema: &str, times: usize) {
        self.shared
            .lock()
            .unwrap()
            .truncated
            .insert(schema.to_owned(), times);
    }

    /// Makes every request answer with a status, or work again for `None`.
    pub fn fail(&self, status: Option<u16>) {
        self.shared.lock().unwrap().failure = status;
    }

    /// Makes every request wait this long before its answer, so a client with a shorter
    /// timeout gives up on it; `None` answers at once again.
    pub fn stall(&self, wait: Option<Duration>) {
        self.shared.lock().unwrap().stall = wait;
    }

    /// Makes every request whose body holds `text` answer with a status; the others work.
    pub fn fail_containing(&self, text: &str, status: u16) {
        self.shared.lock().unwrap().failure_for = Some((text.to_owned(), status));
    }

    pub fn last_user_message(&self) -> Option<String> {
        self.shared.lock().unwrap().last_user_message.clone()
    }

    /// How many requests named this schema.
    pub fn calls(&self, schema: &str) -> usize {
        self.shared
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|name| *name == schema)
            .count()
    }
}
