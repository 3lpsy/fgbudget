use serde_json::{Map, Value};

use crate::OidcError;

/// The claims an account is matched by, in upstream's order: the first one present wins.
const IDENTITY_CLAIMS: [&str; 5] = ["preferred_username", "login", "email", "id", "sub"];
const MAX_CLAIM_CHARS: usize = 255;

/// Who the provider's UserInfo endpoint says the access token belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserInfo {
    pub identity: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

impl UserInfo {
    /// Reads the claims fgbudget uses. A provider that gives none of the identity claims
    /// identifies nobody.
    pub fn from_claims(claims: &Map<String, Value>) -> Result<Self, OidcError> {
        // Upstream takes the first claim that is not null; one of no usable form ends the search.
        let identity = IDENTITY_CLAIMS
            .iter()
            .find_map(|name| claims.get(*name).filter(|value| !value.is_null()))
            .and_then(text)
            .ok_or(OidcError::NoIdentity)?;
        Ok(Self {
            identity,
            name: claims.get("name").and_then(text),
            email: claims.get("email").and_then(text),
        })
    }
}

/// A claim as text: a string, or a number such as a numeric account id. Blank, oversized or
/// structured values are no claim at all.
fn text(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    let is_usable = !text.is_empty()
        && text.chars().count() <= MAX_CLAIM_CHARS
        && !text.chars().any(char::is_control);
    is_usable.then_some(text)
}
