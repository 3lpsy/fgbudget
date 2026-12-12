use serde_json::{Value, json};

use super::ChatRequest;
use crate::{ChatMessage, ToolChoice};

/// The chat completions body of one request. Temperature 0: the same conversation gets the
/// same reply, which keeps a turn's tool calls reproducible.
pub(crate) fn body(
    model: &str,
    request: ChatRequest<'_>,
    max_tokens: u32,
    thinking: bool,
) -> Value {
    let messages: Vec<Value> = request.messages.iter().map(message).collect();
    let mut body = json!({
        "model": model,
        "messages": messages,
        "temperature": 0,
        "max_tokens": max_tokens,
        "stream": false,
    });
    if !request.tools.is_empty() {
        let tools: Vec<Value> = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.parameters,
                    },
                })
            })
            .collect();
        body["tools"] = Value::Array(tools);
        body["tool_choice"] = json!(match request.choice {
            ToolChoice::Auto => "auto",
            ToolChoice::None => "none",
        });
    }
    // A reasoning model spends the whole budget before its answer unless its template is told.
    if !thinking {
        body["chat_template_kwargs"] = json!({"enable_thinking": false});
    }
    body
}

fn message(message: &ChatMessage) -> Value {
    match message {
        ChatMessage::System(text) => json!({"role": "system", "content": text}),
        ChatMessage::User(text) => json!({"role": "user", "content": text}),
        ChatMessage::Assistant { text, calls } => {
            let mut said = json!({"role": "assistant", "content": text});
            if !calls.is_empty() {
                let calls: Vec<Value> = calls
                    .iter()
                    .map(|call| {
                        json!({
                            "id": call.id,
                            "type": "function",
                            "function": {"name": call.name, "arguments": call.arguments},
                        })
                    })
                    .collect();
                said["tool_calls"] = Value::Array(calls);
            }
            said
        }
        ChatMessage::Tool { call_id, content } => {
            json!({"role": "tool", "tool_call_id": call_id, "content": content})
        }
    }
}
