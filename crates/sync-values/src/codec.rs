use crate::number_format::js_number_to_string;
use crate::parse_float::js_parse_float;
use crate::{Value, ValueError};

/// The string for `Message.value`. An unknown value goes back out exactly as it came in.
pub fn serialize(value: &Value) -> Result<String, ValueError> {
    Ok(match value {
        Value::Null => "0:".to_owned(),
        Value::Number(number) => format!("N:{}", js_number_to_string(*number)?),
        Value::String(text) => format!("S:{text}"),
        Value::Unknown(raw) => raw.clone(),
    })
}

/// Upstream's `deserializeValue`: the tag is one of `0`, `N`, `S` followed by `:`, and
/// anything else is an error. `0:` ignores what follows it.
pub fn deserialize(encoded: &str) -> Result<Value, ValueError> {
    let invalid = || ValueError::InvalidTypeKey(encoded.to_owned());
    // A tag is ASCII, so byte 2 is a character boundary whenever the tag matches.
    let (tag, rest) = encoded.split_at_checked(2).ok_or_else(invalid)?;
    match tag {
        "0:" => Ok(Value::Null),
        "N:" => Ok(Value::Number(js_parse_float(rest))),
        "S:" => Ok(Value::String(rest.to_owned())),
        _ => Err(invalid()),
    }
}

/// Upstream's `deserializeValueSafe`, for inbound messages: a tag from a newer client is
/// carried as `Value::Unknown` instead of failing the sync.
pub fn deserialize_safe(encoded: &str) -> Value {
    deserialize(encoded).unwrap_or_else(|_| Value::Unknown(encoded.to_owned()))
}
