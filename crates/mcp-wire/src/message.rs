use serde_json::{Map, Value as Json, json};

use crate::answer::{Answer, Id};
use crate::codes::{
    HEADER_MISMATCH, INVALID_PARAMS, INVALID_REQUEST, PARSE_ERROR, UNSUPPORTED_VERSION,
};
use crate::headers::{Header, Sent, is_name};
use crate::version::{Era, LEGACY_DEFAULT, MODERN, SUPPORTED, legacy};

const VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_META: &str = "io.modelcontextprotocol/clientCapabilities";
/// The longest version string an error repeats.
const MAX_ECHOED_CHARS: usize = 32;

/// A request to answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: Id,
    pub method: String,
    pub params: Map<String, Json>,
    pub era: Era,
}

/// A message read from a POST body.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Request(Request),
    /// A notification or a response: nothing to answer but 202.
    Accepted,
}

fn refused(status: u16, id: Option<&Id>, code: i64, message: &str) -> Answer {
    Answer::error(status, id, code, message, None)
}

/// Reads one message and decides its era. Every refusal here is an answer for the client.
pub fn read(body: &[u8], sent: Sent<'_>) -> Result<Incoming, Answer> {
    let message: Json = serde_json::from_slice(body)
        .map_err(|_| refused(400, None, PARSE_ERROR, "The body is not JSON"))?;
    let message = match message {
        Json::Object(map) => map,
        Json::Array(_) => {
            return Err(refused(
                400,
                None,
                INVALID_REQUEST,
                "Batches are not served",
            ));
        }
        _ => {
            return Err(refused(
                400,
                None,
                INVALID_REQUEST,
                "A message is an object",
            ));
        }
    };
    if message.get("jsonrpc") != Some(&json!("2.0")) {
        return Err(refused(
            400,
            None,
            INVALID_REQUEST,
            "jsonrpc must be \"2.0\"",
        ));
    }
    let id = match message.get("id") {
        None => None,
        Some(Json::String(text)) => Some(Id::Text(text.clone())),
        Some(Json::Number(number)) if number.is_i64() || number.is_u64() => number
            .as_i64()
            .map(Id::Number)
            .map(Some)
            .ok_or_else(|| refused(400, None, INVALID_REQUEST, "id is too large"))?,
        Some(_) => {
            return Err(refused(
                400,
                None,
                INVALID_REQUEST,
                "id is a string or an integer",
            ));
        }
    };
    let Some(method) = message.get("method") else {
        // A client's reply to a request of ours: none are sent, so it is only taken.
        let is_response = message.contains_key("result") || message.contains_key("error");
        return match (id, is_response) {
            (Some(_), true) => Ok(Incoming::Accepted),
            _ => Err(refused(
                400,
                None,
                INVALID_REQUEST,
                "A message names a method",
            )),
        };
    };
    let Json::String(method) = method else {
        return Err(refused(
            400,
            id.as_ref(),
            INVALID_REQUEST,
            "method is a string",
        ));
    };
    let params = match message.get("params") {
        None => Map::new(),
        Some(Json::Object(params)) => params.clone(),
        Some(_) => {
            return Err(refused(
                400,
                id.as_ref(),
                INVALID_REQUEST,
                "params is an object",
            ));
        }
    };
    let era = era(&params, sent, id.as_ref())?;
    if era == Era::Modern {
        ensure_modern_headers(method, &params, sent, id.as_ref())?;
    }
    match id {
        None => Ok(Incoming::Accepted),
        Some(id) => Ok(Incoming::Request(Request {
            id,
            method: method.clone(),
            params,
            era,
        })),
    }
}

fn unsupported(id: Option<&Id>, requested: &str) -> Answer {
    let requested: String = requested.chars().take(MAX_ECHOED_CHARS).collect();
    let data = json!({ "supported": SUPPORTED, "requested": requested });
    let message = "This protocol version is not supported";
    Answer::error(400, id, UNSUPPORTED_VERSION, message, Some(data))
}

/// Modern when `_meta` names a version, or the header names one that is not legacy;
/// legacy otherwise, at the header's version or the default.
fn era(params: &Map<String, Json>, sent: Sent<'_>, id: Option<&Id>) -> Result<Era, Answer> {
    let named = params.get("_meta").and_then(|meta| meta.get(VERSION_META));
    if let Some(named) = named {
        return match named {
            Json::String(version) if version == MODERN => Ok(Era::Modern),
            Json::String(version) => Err(unsupported(id, version)),
            _ => Err(refused(
                400,
                id,
                INVALID_PARAMS,
                "The protocol version is a string",
            )),
        };
    }
    match sent.protocol_version {
        Header::Absent => Ok(Era::Legacy(LEGACY_DEFAULT)),
        Header::Unusable => {
            let message = "MCP-Protocol-Version must be sent once";
            Err(refused(400, id, HEADER_MISMATCH, message))
        }
        Header::Once(version) => match legacy(version) {
            Some(version) => Ok(Era::Legacy(version)),
            None if version == MODERN => {
                let message = "params._meta must name the protocol version";
                Err(refused(400, id, INVALID_PARAMS, message))
            }
            None => Err(unsupported(id, version)),
        },
    }
}

/// A modern request repeats its version, method and tool in headers a front can route by;
/// each must say what the body says.
fn ensure_modern_headers(
    method: &str,
    params: &Map<String, Json>,
    sent: Sent<'_>,
    id: Option<&Id>,
) -> Result<(), Answer> {
    let mismatch = |header: &str| {
        let message = format!("The {header} header is missing or does not match the body");
        Err(refused(400, id, HEADER_MISMATCH, &message))
    };
    if sent.protocol_version != Header::Once(MODERN) {
        return mismatch("MCP-Protocol-Version");
    }
    let meta = params.get("_meta");
    if !meta
        .and_then(|meta| meta.get(CAPABILITIES_META))
        .is_some_and(Json::is_object)
    {
        let message = "params._meta must carry the client's capabilities";
        return Err(refused(400, id, INVALID_PARAMS, message));
    }
    if sent.method != Header::Once(method) {
        return mismatch("Mcp-Method");
    }
    // A call that names no tool is refused for its params, not for its header.
    if method == "tools/call"
        && let Some(name) = params.get("name").and_then(Json::as_str)
        && !is_name(sent.name, name)
    {
        return mismatch("Mcp-Name");
    }
    Ok(())
}
