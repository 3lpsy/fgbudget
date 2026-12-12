use regex::{Regex, RegexBuilder};
use serde_json::Value;

use super::pattern::translate;
use crate::error::{RuleError, RuleErrorKind};

/// Longest general regex compiled. Canonical literal prefixes and suffixes use string comparisons.
pub const PATTERN_MAX_BYTES: usize = 2048;
/// Ceiling on a compiled pattern's program, which bounds the memory a budget file can ask for.
pub const PATTERN_SIZE_LIMIT: usize = 1 << 20;

/// `None` matches nothing, as an invalid pattern does upstream: one JavaScript rejects, one
/// over a limit, or one that needs what the `regex` crate lacks.
pub(crate) fn compile_pattern(pattern: &str) -> Option<Regex> {
    if pattern.len() > PATTERN_MAX_BYTES {
        return None;
    }
    RegexBuilder::new(&translate(pattern)?)
        .size_limit(PATTERN_SIZE_LIMIT)
        .dfa_size_limit(PATTERN_SIZE_LIMIT)
        .build()
        .ok()
}

pub(crate) fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// JavaScript's `String(value)` for the scalars an id condition may hold in place of a string.
pub(crate) fn js_string(value: &Value, field: &str) -> Result<String, RuleError> {
    match value {
        Value::Null => Ok("null".to_owned()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) if n.is_i64() || n.is_u64() => Ok(n.to_string()),
        _ => Err(RuleError::new(
            RuleErrorKind::Unsupported,
            format!("Value is not a string (field: {field})"),
        )),
    }
}

/// Upstream's `extractTagsForFilter`: each run of characters that are neither `#` nor white
/// space, once, with a single `#` in front.
pub(crate) fn extract_tags(value: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for word in value
        .split(|c: char| c == '#' || is_js_space(c))
        .filter(|w| !w.is_empty())
    {
        let tag = format!("#{word}");
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// What `\s` matches in a JavaScript regular expression, and what `trim` removes.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}
