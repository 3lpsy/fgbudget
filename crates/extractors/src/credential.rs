use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;
use serde_json::Value;

/// The header Actual clients send their session token in.
const TOKEN_HEADER: &str = "x-actual-token";

/// What a JSON body says of the caller's token.
pub(crate) enum BodyToken {
    Absent,
    Present(String),
    /// A truthy `token` that is not text. Upstream looks it up and finds nothing.
    Unusable,
}

#[derive(Deserialize)]
struct TokenProbe {
    token: Option<Value>,
}

pub(crate) fn is_json(headers: &HeaderMap) -> bool {
    let content_type = headers.get(CONTENT_TYPE).and_then(|v| v.to_str().ok());
    content_type.is_some_and(|value| {
        let essence = value.split(';').next().unwrap_or_default().trim();
        essence.eq_ignore_ascii_case("application/json")
    })
}

/// The `token` of a JSON object body, when it has a truthy one, as upstream reads it. A body
/// that is not a JSON object has none; whether it is acceptable is its handler's to say.
pub(crate) fn body_token(bytes: &[u8]) -> BodyToken {
    let Ok(TokenProbe { token: Some(token) }) = serde_json::from_slice(bytes) else {
        return BodyToken::Absent;
    };
    match token {
        Value::String(token) if !token.is_empty() => BodyToken::Present(token),
        Value::Null | Value::Bool(false) | Value::String(_) => BodyToken::Absent,
        Value::Number(number) if number.as_f64() == Some(0.0) => BodyToken::Absent,
        _ => BodyToken::Unusable,
    }
}

/// The credential in the headers: `x-actual-token`, else `Authorization: Bearer`. A header
/// sent twice names no credential.
pub fn header_credential(headers: &HeaderMap) -> Option<&str> {
    single(headers, TOKEN_HEADER).or_else(|| bearer_credential(headers))
}

/// The credential of `Authorization: Bearer` alone, sent once.
pub fn bearer_credential(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = single(headers, AUTHORIZATION.as_str())?.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(value), None) => value.to_str().ok().filter(|value| !value.is_empty()),
        _ => None,
    }
}
