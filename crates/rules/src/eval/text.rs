use crate::compile::Test;
use crate::compile::is_js_space;

/// A string or id field against its test. `value` is already lower-cased; `None` is null.
pub(crate) fn is_match(test: &Test, value: Option<&str>) -> bool {
    match test {
        Test::Is {
            operand,
            unequal,
            negate,
        } => (!unequal && operand.as_deref() == value) != *negate,
        // Every remaining operator is false on null, the negated ones included.
        _ => value.is_some_and(|value| match test {
            Test::Contains { needle, negate } => value.contains(needle.as_str()) != *negate,
            Test::StartsWith(text) => value.starts_with(text.as_str()),
            Test::EndsWith(text) => value.ends_with(text.as_str()),
            Test::Matches(pattern) => pattern.as_ref().is_some_and(|p| p.is_match(value)),
            Test::OneOf { values, negate, .. } => values.iter().any(|v| v == value) != *negate,
            Test::Tags { tags, any: true } => tags.iter().any(|tag| is_tagged(value, tag)),
            Test::Tags { tags, any: false } => tags.iter().all(|tag| is_tagged(value, tag)),
            _ => false,
        }),
    }
}

/// Upstream's `(?<!#)<tag>([\s#]|$)`: the tag, not preceded by `#`, ending at white space, `#`
/// or the end. `tag` starts with `#`.
fn is_tagged(text: &str, tag: &str) -> bool {
    text.match_indices(tag).any(|(at, _)| {
        let after = text[at + tag.len()..].chars().next();
        !text[..at].ends_with('#') && after.is_none_or(|c| c == '#' || is_js_space(c))
    })
}
