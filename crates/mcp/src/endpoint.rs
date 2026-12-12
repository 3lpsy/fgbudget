use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::HeaderMap;
use axum::http::header::CONTENT_TYPE;
use axum::response::Response;
use chrono::Utc;
use fgbudget_auth::Via;
use fgbudget_extractors::Actor;
use fgbudget_handlers::AppState;
use fgbudget_mcp_wire::codes::REFUSED;
use fgbudget_mcp_wire::{Answer, Header, Incoming, Sent, read};
use fgbudget_proposals::Origin;
use fgbudget_tools::Caller;
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use crate::dispatch::dispatch;
use crate::refused::{refused, respond};

/// `POST /mcp`, behind the guard that admitted the key and its origin: the switch, the key's
/// count of calls, the body's type, then the message.
pub(crate) async fn endpoint(
    State(state): State<AppState>,
    Actor(actor): Actor,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let gate = &state.mcp;
    if !gate.settings.enabled {
        return refused(&ApiError::feature_disabled(
            "MCP is switched off on this server",
        ));
    }
    let origin_ref = match &actor.via {
        Via::ApiKey { id, .. } => id.to_string(),
        Via::McpGrant { grant_id, .. } => format!("grant:{grant_id}"),
        Via::OAuth { .. } => format!("oauth:{}", actor.user_id),
        Via::Session { .. } => {
            return refused(&ApiError::unauthenticated(
                "A bearer credential is required",
            ));
        }
    };
    if !gate.calls.is_allowed(&origin_ref, Utc::now().timestamp()) {
        let message = "Too many calls with this key; try again in a minute";
        return refused(&ApiError::rate_limited(message));
    }
    if !is_json(&headers) {
        let data = Some(json!({ "code": "invalid" }));
        let message = "The body must be application/json";
        return respond(Answer::error(415, None, REFUSED, message, data));
    }
    let Ok(body) = body else {
        let data = Some(json!({ "code": "invalid" }));
        return respond(Answer::error(
            413,
            None,
            REFUSED,
            "The body is too large",
            data,
        ));
    };
    let sent = Sent {
        protocol_version: header(&headers, "mcp-protocol-version"),
        method: header(&headers, "mcp-method"),
        name: header(&headers, "mcp-name"),
    };
    let caller = Caller {
        actor,
        origin: Origin::Mcp,
        origin_ref: Some(origin_ref),
        may_propose: gate.settings.allow_proposals,
    };
    let answer = match read(&body, sent) {
        Ok(Incoming::Accepted) => Answer::accepted(),
        Ok(Incoming::Request(request)) => dispatch(&state, &caller, request).await,
        Err(refusal) => refusal,
    };
    respond(answer)
}

fn is_json(headers: &HeaderMap) -> bool {
    let value = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    let essence = value.and_then(|value| value.split(';').next());
    essence.is_some_and(|essence| essence.trim().eq_ignore_ascii_case("application/json"))
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Header<'a> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (None, _) => Header::Absent,
        (Some(value), None) => value.to_str().map_or(Header::Unusable, Header::Once),
        (Some(_), Some(_)) => Header::Unusable,
    }
}
