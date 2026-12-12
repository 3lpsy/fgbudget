//! HTML reduced to its text. Nothing is fetched, rendered or run: tags are dropped, the
//! contents of script, style and head are dropped with them, and what is left is text.

/// Elements whose contents are never text a person reads.
const SKIPPED: [&str; 6] = ["script", "style", "head", "template", "noscript", "svg"];
/// Elements that end a line.
const BLOCKS: [&str; 15] = [
    "br", "p", "div", "tr", "li", "table", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "ul", "ol",
];
/// The longest entity between `&` and `;` that is decoded: `#x10FFFF`.
const MAX_ENTITY_BYTES: usize = 8;

pub(crate) fn to_text(html: &str) -> String {
    // Same byte offsets as `html`, so a tag found in one is cut from the other.
    let lower = html.to_ascii_lowercase();
    let mut text = String::new();
    let mut at = 0;
    while let Some(open) = lower[at..].find('<').map(|found| at + found) {
        push_decoded(&mut text, &html[at..open]);
        let tag_start = open + 1;
        if lower[tag_start..].starts_with("!--") {
            at = end_after(&lower, tag_start, "-->");
            continue;
        }
        let Some(close) = lower[tag_start..].find('>').map(|found| tag_start + found) else {
            // An unclosed tag swallows the rest, as it would in a browser.
            return text;
        };
        at = close + 1;
        let tag = &lower[tag_start..close];
        let is_closing = tag.starts_with('/');
        let name: &str = tag
            .trim_start_matches('/')
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or("");
        if !is_closing && SKIPPED.contains(&name) {
            at = end_after(&lower, at, &format!("</{name}"));
            at = lower[at..]
                .find('>')
                .map_or(lower.len(), |found| at + found + 1);
        } else if BLOCKS.contains(&name) {
            text.push('\n');
        } else if matches!(name, "td" | "th") {
            text.push(' ');
        }
    }
    push_decoded(&mut text, &html[at..]);
    text
}

// The offset just past the next `marker` at or after `from`, or the end when there is none.
fn end_after(lower: &str, from: usize, marker: &str) -> usize {
    lower[from..]
        .find(marker)
        .map_or(lower.len(), |found| from + found + marker.len())
}

// Text between tags, with the handful of entities receipts use turned back into characters.
// The `;` is looked for within an entity's length only, so a run of `&` stays linear.
fn push_decoded(text: &mut String, raw: &str) {
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        text.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let entity = after
            .bytes()
            .take(MAX_ENTITY_BYTES + 1)
            .position(|byte| byte == b';')
            .map(|end| &after[..end]);
        match entity.and_then(decode) {
            Some(decoded) => {
                text.push(decoded);
                rest = &after[entity.map_or(0, str::len) + 1..];
            }
            None => {
                text.push('&');
                rest = after;
            }
        }
    }
    text.push_str(rest);
}

fn decode(entity: &str) -> Option<char> {
    let named = match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    let code = entity.strip_prefix('#')?;
    let value = match code.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => code.parse().ok()?,
    };
    // A control character has no place in text; `tidy` would drop it anyway.
    char::from_u32(value).filter(|c| !c.is_control())
}
