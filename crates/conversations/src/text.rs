/// The longest text one message keeps: a person's message or an answer.
pub const MAX_TEXT_CHARS: usize = 20_000;
/// A title is the first message's beginning.
pub const MAX_TITLE_CHARS: usize = 80;

/// Text kept and shown as it was written: line breaks and tabs stay, other control and
/// invisible characters go, and it is cut to `max_chars`.
pub fn cleaned(text: &str, max_chars: usize) -> String {
    let kept = text
        .chars()
        .filter(|c| matches!(c, '\n' | '\t') || !(c.is_control() || is_invisible(*c)))
        .take(max_chars);
    kept.collect::<String>().trim().to_owned()
}

/// The first message on one line, cut to a title.
pub fn title(first: &str) -> String {
    let words: Vec<&str> = first
        .split(|c: char| c.is_whitespace() || c.is_control() || is_invisible(c))
        .filter(|word| !word.is_empty())
        .collect();
    let line = words.join(" ");
    match line.char_indices().nth(MAX_TITLE_CHARS) {
        Some((cut, _)) => format!("{}…", line[..cut].trim_end()),
        None => line,
    }
}

// Format characters that hide or reorder text: zero-width, bidirectional overrides, the BOM.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}'
            | '\u{FEFF}'
    )
}
