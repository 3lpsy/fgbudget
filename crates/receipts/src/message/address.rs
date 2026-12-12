const MAX_ADDRESS_BYTES: usize = 254;

/// A bare `local@domain`, lower-cased, or `None` when the text is anything else.
pub(crate) fn normalize(text: &str) -> Option<String> {
    let address = text.trim().to_ascii_lowercase();
    let (local, domain) = address.split_once('@')?;
    let is_plain = address.len() <= MAX_ADDRESS_BYTES
        && address.chars().all(|c| c.is_ascii_graphic())
        && !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !address.contains(['<', '>', '"', ',', ';', '(', ')']);
    is_plain.then_some(address)
}

/// The first address inside free text such as `Name <a@b.test>` or `a@b.test [mailto:...]`.
pub(crate) fn find(text: &str) -> Option<String> {
    let is_separator = |c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '<' | '>' | '[' | ']' | '(' | ')' | '"' | '\'' | ',' | ';'
            )
    };
    text.split(is_separator)
        .filter(|word| word.contains('@'))
        .find_map(|word| {
            let word = word.strip_prefix("mailto:").unwrap_or(word);
            normalize(word.trim_matches(['*', '.', ':']))
        })
}
