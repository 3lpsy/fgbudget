use std::borrow::Cow;

use unicode_normalization::UnicodeNormalization;

/// Lowercased, decomposed and without combining accents: upstream's `NORMALISE`. ASCII text
/// only lowercases, and comes back borrowed when it already is.
pub fn fold(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        return if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
            Cow::Owned(text.to_ascii_lowercase())
        } else {
            Cow::Borrowed(text)
        };
    }
    let folded = text
        .to_lowercase()
        .nfd()
        .filter(|c| !is_accent(*c))
        .collect();
    Cow::Owned(folded)
}

/// The combining diacritical marks block, which upstream strips.
fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}
