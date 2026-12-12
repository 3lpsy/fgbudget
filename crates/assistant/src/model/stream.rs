use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Value, json};

use super::{ModelError, read};
use crate::{Journal, Reply};

const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_FRAME: usize = 256 * 1024;

#[derive(Default)]
struct Function {
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
struct Completion {
    text: String,
    calls: BTreeMap<usize, Function>,
    finish: Option<String>,
}

fn invalid() -> ModelError {
    ModelError::Unusable("invalid streaming completion".into())
}

impl Completion {
    async fn frame(&mut self, data: &[u8], journal: &dyn Journal) -> Result<bool, ModelError> {
        if data == b"[DONE]" {
            return Ok(true);
        }
        let obj: Value = serde_json::from_slice(data).map_err(|_| invalid())?;
        let choices = obj["choices"].as_array().ok_or_else(invalid)?;
        for choice in choices
            .iter()
            .filter(|c| c["index"].as_u64().unwrap_or(0) == 0)
        {
            if let Some(reason) = choice["finish_reason"].as_str() {
                self.finish = Some(reason.into());
            }
            let delta = &choice["delta"];
            if let Some(text) = delta["content"].as_str() {
                self.text.push_str(text);
                journal.delta(text).await;
            }
            if let Some(calls) = delta["tool_calls"].as_array() {
                for delta in calls {
                    let index = delta["index"]
                        .as_u64()
                        .filter(|i| *i < 32)
                        .ok_or_else(invalid)? as usize;
                    let call = self.calls.entry(index).or_default();
                    if let Some(id) = delta["id"].as_str() {
                        call.id.push_str(id);
                    }
                    if let Some(name) = delta["function"]["name"].as_str() {
                        call.name.push_str(name);
                    }
                    if let Some(args) = delta["function"]["arguments"].as_str() {
                        call.arguments.push_str(args);
                    }
                }
            }
        }
        Ok(false)
    }

    fn finish(self) -> Result<Reply, ModelError> {
        let reason = self.finish.ok_or_else(invalid)?;
        let calls = self
            .calls
            .into_values()
            .map(|c| json!({"id":c.id,"function":{"name":c.name,"arguments":c.arguments}}))
            .collect::<Vec<_>>();
        let whole = json!({"choices":[{"finish_reason":reason,"message":{"content":self.text,"tool_calls":calls}}]});
        read(&serde_json::to_vec(&whole).map_err(|_| invalid())?)
    }
}

/// SSE line boundaries are independent of HTTP chunks and UTF-8 character boundaries. A
/// stream may run long; one that sends nothing for `idle` is over.
pub(crate) async fn completion(
    mut response: reqwest::Response,
    journal: &dyn Journal,
    idle: Duration,
) -> Result<Reply, ModelError> {
    let mut completion = Completion::default();
    let mut line = Vec::new();
    let mut frame = Vec::new();
    let mut total = 0;
    loop {
        let read = tokio::time::timeout(idle, response.chunk()).await;
        let read = read.map_err(|_| ModelError::Unavailable("stream stalled".into()))?;
        let read = read.map_err(|_| ModelError::Unavailable("stream interrupted".into()))?;
        let Some(chunk) = read else {
            break;
        };
        total += chunk.len();
        if total > MAX_BYTES {
            return Err(invalid());
        }
        for part in chunk.split_inclusive(|&b| b == b'\n') {
            line.extend_from_slice(part);
            if frame.len() + line.len() > MAX_FRAME {
                return Err(invalid());
            }
            if !line.ends_with(b"\n") {
                continue;
            }
            line.pop();
            if line.ends_with(b"\r") {
                line.pop();
            }
            if line.is_empty() && !frame.is_empty() {
                frame.pop();
                if completion.frame(&frame, journal).await? {
                    return completion.finish();
                }
                frame.clear();
            } else if let Some(data) = line.strip_prefix(b"data:") {
                frame.extend_from_slice(data.strip_prefix(b" ").unwrap_or(data));
                frame.push(b'\n');
            }
            line.clear();
        }
    }
    Err(ModelError::Unavailable(
        "stream ended before the final event".into(),
    ))
}
