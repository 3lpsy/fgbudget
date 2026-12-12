use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use serde_json::{Value, json};

#[derive(Default)]
struct Chat {
    script: VecDeque<Value>,
    requests: Vec<Value>,
}

type Shared = Arc<Mutex<Chat>>;

/// An OpenAI-compatible chat completions endpoint on loopback that answers a script, one
/// reply per request, as the assistant's model would. With the script spent it answers 503.
pub struct FakeChat {
    address: SocketAddr,
    shared: Shared,
}

async fn complete(State(shared): State<Shared>, body: String) -> (StatusCode, String) {
    let request: Value = serde_json::from_str(&body).unwrap();
    let mut chat = shared.lock().unwrap();
    chat.requests.push(request);
    match chat.script.pop_front() {
        Some(message) => {
            let finish = if message.get("tool_calls").is_some() {
                "tool_calls"
            } else {
                "stop"
            };
            let answer = json!({
                "id": "cmpl-1",
                "choices": [{"index": 0, "finish_reason": finish, "message": message}],
            });
            (StatusCode::OK, answer.to_string())
        }
        None => (StatusCode::SERVICE_UNAVAILABLE, String::new()),
    }
}

impl FakeChat {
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

    /// The next reply only says `text`.
    pub fn says(&self, text: &str) {
        let message = json!({"role": "assistant", "content": text});
        self.shared.lock().unwrap().script.push_back(message);
    }

    /// The next reply calls one tool with these arguments.
    pub fn calls(&self, tool: &str, arguments: Value) {
        let call = json!({"id": "call-1", "type": "function",
                          "function": {"name": tool, "arguments": arguments.to_string()}});
        let message = json!({"role": "assistant", "content": null, "tool_calls": [call]});
        self.shared.lock().unwrap().script.push_back(message);
    }

    /// Every request body so far, oldest first.
    pub fn requests(&self) -> Vec<Value> {
        self.shared.lock().unwrap().requests.clone()
    }
}
