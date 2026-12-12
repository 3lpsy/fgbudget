use axum::Json;
use axum::http::header::WWW_AUTHENTICATE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use fgbudget_mcp_wire::Answer;
use fgbudget_mcp_wire::codes::{INTERNAL_ERROR, REFUSED};
use fgbudget_wire_meta::ApiError;
use serde_json::json;

/// A refusal before the message is read: a JSON-RPC error without an id, at the status of
/// `error`, with its house code as `data.code`. A 401 says the endpoint takes a bearer key.
pub fn refused(error: &ApiError) -> Response {
    let status = error.status();
    let (code, message) = match error.first() {
        Some((_, code, message)) => (code, message.unwrap_or_else(|| "Refused".to_owned())),
        None => ("invalid".to_owned(), "Refused".to_owned()),
    };
    let rpc = if status >= 500 {
        INTERNAL_ERROR
    } else {
        REFUSED
    };
    let data = Some(json!({ "code": code }));
    let mut response = respond(Answer::error(status, None, rpc, &message, data));
    if status == 401 {
        let bearer = HeaderValue::from_static("Bearer");
        response.headers_mut().insert(WWW_AUTHENTICATE, bearer);
    }
    response
}

/// An answer as the HTTP response: its status, and its JSON body when it has one.
pub(crate) fn respond(answer: Answer) -> Response {
    let status = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    match answer.body {
        Some(body) => (status, Json(body)).into_response(),
        None => status.into_response(),
    }
}
