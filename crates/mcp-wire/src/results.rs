use serde_json::{Map, Value as Json, json};

use crate::answer::ServerInfo;
use crate::version::{Era, LEGACY, SUPPORTED, legacy};

/// How long a client may keep the discovery and the tool list before asking again.
pub const TTL_MS: u64 = 300_000;

fn object(value: Json) -> Map<String, Json> {
    match value {
        Json::Object(map) => map,
        _ => Map::new(),
    }
}

fn capabilities() -> Json {
    json!({ "tools": { "listChanged": false } })
}

/// `server/discover`: the same for every caller, so any cache may keep it.
pub fn discover(instructions: &str) -> Map<String, Json> {
    object(json!({
        "supportedVersions": SUPPORTED,
        "capabilities": capabilities(),
        "instructions": instructions,
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    }))
}

/// A legacy `initialize`: the version asked for when it is served, else the newest legacy one.
pub fn initialize(
    asked: Option<&str>,
    server: ServerInfo,
    instructions: &str,
) -> Map<String, Json> {
    let version = asked.and_then(legacy).unwrap_or(LEGACY[0]);
    object(json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server.json(),
        "instructions": instructions,
    }))
}

/// One tool as `tools/list` shows it.
pub struct Listed<'a> {
    pub name: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub input_schema: Json,
    pub output_schema: Json,
    pub is_read_only: bool,
    pub is_destructive: bool,
}

/// `tools/list`. The tools depend on the caller's key, so a modern list is cached privately.
pub fn tool_list(era: Era, tools: Vec<Listed<'_>>) -> Map<String, Json> {
    let tools: Vec<Json> = tools
        .into_iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "title": tool.title,
                "description": tool.description,
                "inputSchema": tool.input_schema,
                "outputSchema": tool.output_schema,
                "annotations": {
                    "title": tool.title,
                    "readOnlyHint": tool.is_read_only,
                    "destructiveHint": tool.is_destructive,
                    "openWorldHint": false,
                },
            })
        })
        .collect();
    let mut list = object(json!({ "tools": tools }));
    if era == Era::Modern {
        list.insert("ttlMs".to_owned(), json!(TTL_MS));
        list.insert("cacheScope".to_owned(), json!("private"));
    }
    list
}

/// A tool's answer, as structured content and as the same JSON in text for older clients.
pub fn tool_done(answer: Map<String, Json>) -> Map<String, Json> {
    let text = Json::Object(answer.clone()).to_string();
    object(json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": answer,
        "isError": false,
    }))
}

/// A refused call: a result the model reads and can correct, not a protocol error.
pub fn tool_refused(code: &str, message: &str) -> Map<String, Json> {
    object(json!({
        "content": [{ "type": "text", "text": message }],
        "structuredContent": { "error": { "code": code, "message": message } },
        "isError": true,
    }))
}
