use super::class;
use super::escape::{self, Escape, literal};

// What `.` matches in JavaScript: anything but its four line terminators.
const DOT: &str = "[^\\n\\r\\x{2028}\\x{2029}]";

/// Reads `{n}`, `{n,}` or `{n,m}` at the start of `chars`: its length and whether it is in order.
fn braces(chars: &[char]) -> Option<(usize, bool)> {
    let close = chars.iter().position(|c| *c == '}')?;
    let inner: String = chars[1..close].iter().collect();
    let (min, max) = match inner.split_once(',') {
        Some((min, max)) => (min, Some(max)),
        None => (inner.as_str(), None),
    };
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !is_number(min) || !max.is_none_or(|max| max.is_empty() || is_number(max)) {
        return None;
    }
    // Numbers too long to compare are left for the size limit to refuse.
    let ordered = match max.filter(|max| !max.is_empty()) {
        Some(max) => match (min.parse::<u32>(), max.parse::<u32>()) {
            (Ok(min), Ok(max)) => min <= max,
            _ => false,
        },
        None => min.parse::<u32>().is_ok(),
    };
    Some((close + 1, ordered))
}

fn is_quantifier(chars: &[char]) -> bool {
    match chars.first() {
        Some('*' | '+' | '?') => true,
        Some('{') => braces(chars).is_some(),
        _ => false,
    }
}

/// Rewrites a JavaScript pattern (no flags) as one the `regex` crate reads the same way.
/// `None` is a pattern JavaScript rejects, or one that needs what `regex` lacks: look-around,
/// back-references, or a character outside the Basic Multilingual Plane where JavaScript's
/// two code units would show.
pub(crate) fn translate(pattern: &str) -> Option<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let named = pattern.contains("(?<");
    let mut out = String::new();
    let (mut at, mut depth) = (0, 0u32);
    // Whether a quantifier may follow what was just read.
    let mut atom = false;
    while let Some(&c) = chars.get(at) {
        let rest = &chars[at..];
        let mut used = 1;
        let mut is_atom = true;
        match c {
            '|' | '^' | '$' => {
                out.push(c);
                is_atom = false;
            }
            '(' => {
                depth += 1;
                is_atom = false;
                match (rest.get(1), rest.get(2), rest.get(3)) {
                    (Some('?'), Some(':'), _) => {
                        out.push_str("(?:");
                        used = 3;
                    }
                    (Some('?'), Some('<'), Some(next)) if !matches!(next, '=' | '!') => {
                        // The name is dropped: nothing can refer to it.
                        let close = rest.iter().position(|c| *c == '>')?;
                        if close == 3 {
                            return None;
                        }
                        out.push('(');
                        used = close + 1;
                    }
                    (Some('?'), _, _) => return None,
                    _ => out.push('('),
                }
            }
            ')' => {
                depth = depth.checked_sub(1)?;
                out.push(')');
            }
            '*' | '+' | '?' | '{' if c != '{' || braces(rest).is_some() => {
                if !atom {
                    return None;
                }
                if c == '{' {
                    let (length, ordered) = braces(rest)?;
                    if !ordered {
                        return None;
                    }
                    out.extend(&rest[..length]);
                    used = length;
                } else {
                    out.push(c);
                }
                if rest.get(used) == Some(&'?') {
                    out.push('?');
                    used += 1;
                }
                is_atom = false;
            }
            '[' => {
                let (text, length) = class::translate(rest, named)?;
                out.push_str(&text);
                used = length;
            }
            '.' => out.push_str(DOT),
            '\\' => {
                let (escape, length) = escape::read(rest, false, named)?;
                used = length;
                match escape {
                    Escape::Char(code) => literal(&mut out, code),
                    Escape::Set(body, false) => out.push_str(&format!("[{body}]")),
                    Escape::Set(body, true) => out.push_str(&format!("[^{body}]")),
                    Escape::Backslash => literal(&mut out, '\\' as u32),
                    // JavaScript's word characters are ASCII only.
                    Escape::WordBoundary => {
                        out.push_str("(?-u:\\b)");
                        is_atom = false;
                    }
                    Escape::NotWordBoundary => {
                        out.push_str("(?-u:\\B)");
                        is_atom = false;
                    }
                }
            }
            _ => {
                // A quantifier would bind to the second code unit alone.
                if (c as u32) > 0xFFFF && is_quantifier(&rest[1..]) {
                    return None;
                }
                literal(&mut out, c as u32);
            }
        }
        at += used;
        atom = is_atom;
    }
    (depth == 0).then_some(out)
}
