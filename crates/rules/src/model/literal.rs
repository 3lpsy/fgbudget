use super::PlainOp;

const META: &str = r"\^$.*+?()[]{}|";

impl PlainOp {
    /// Actual stores literal prefix and suffix comparisons as anchored JavaScript regexes.
    pub fn literal_pattern(self, value: &str) -> Option<String> {
        let (start, end) = match self {
            Self::StartsWith => ("^(?:", ")"),
            Self::EndsWith => ("(?:", ")$"),
            _ => return None,
        };
        let mut pattern = String::from(start);
        for ch in value.chars() {
            if META.contains(ch) {
                pattern.push('\\');
            }
            pattern.push(ch);
        }
        pattern.push_str(end);
        Some(pattern)
    }

    pub(crate) fn read_literal_pattern(pattern: &str) -> Option<(Self, String)> {
        let (op, body) = if let Some(body) = pattern.strip_prefix("^(?:") {
            (Self::StartsWith, body.strip_suffix(')')?)
        } else {
            (
                Self::EndsWith,
                pattern.strip_prefix("(?:")?.strip_suffix(")$")?,
            )
        };
        if body.is_empty() {
            return None;
        }
        let mut text = String::new();
        let mut chars = body.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                text.push(chars.next().filter(|c| META.contains(*c))?);
            } else if META.contains(ch) {
                return None;
            } else {
                text.push(ch);
            }
        }
        Some((op, text))
    }
}
