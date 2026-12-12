/// Text from a bank, an email or a receipt, made safe to show a model: control characters
/// become spaces, runs of whitespace collapse, and the result is cut to `max_chars`.
pub fn clean(text: &str, max_chars: usize) -> String {
    let mut cleaned = String::new();
    let words = text
        .split(|c: char| c.is_whitespace() || c.is_control() || is_invisible(c))
        .filter(|word| !word.is_empty());
    for word in words {
        if !cleaned.is_empty() {
            cleaned.push(' ');
        }
        cleaned.push_str(word);
    }
    match cleaned.char_indices().nth(max_chars) {
        Some((cut, _)) => cleaned[..cut].trim_end().to_owned(),
        None => cleaned,
    }
}

/// Format characters that hide or reorder text: zero-width, bidirectional overrides, the BOM.
pub fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Minor units as a plain decimal with two places, by integer arithmetic.
pub(crate) fn decimal(amount_minor: i64) -> String {
    let sign = if amount_minor < 0 { "-" } else { "" };
    let magnitude = amount_minor.unsigned_abs();
    format!("{sign}{}.{:02}", magnitude / 100, magnitude % 100)
}
