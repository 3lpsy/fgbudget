/// The words an outline keeps as they are: the keys and constants of the answers asked for.
const KEPT: [&str; 12] = [
    "category",
    "confidence",
    "reason",
    "choices",
    "id",
    "line",
    "lines",
    "json",
    "none",
    "true",
    "false",
    "null",
];

const MAX_SHAPE_CHARS: usize = 200;

/// A reply's outline, for the log: its punctuation and the schema's own words as they are,
/// every other letter as `a` and every digit as `0`, cut to 200 characters. It shows prose
/// around the JSON, a code fence or a wrong key, and nothing a transaction said.
pub(crate) fn shape(text: &str) -> String {
    let mut outline = String::new();
    let mut word = String::new();
    for character in text.chars().take(MAX_SHAPE_CHARS) {
        if character.is_alphabetic() {
            word.push(character);
            continue;
        }
        flush(&mut word, &mut outline);
        if character.is_numeric() {
            outline.push('0');
        } else if character.is_whitespace() || character.is_control() {
            if !outline.ends_with(' ') {
                outline.push(' ');
            }
        } else if character.is_ascii_punctuation() {
            outline.push(character);
        } else {
            outline.push('?');
        }
    }
    flush(&mut word, &mut outline);
    outline
}

// A word the schema names is kept; any other is as many `a` as it had letters.
fn flush(word: &mut String, outline: &mut String) {
    if KEPT.contains(&word.as_str()) {
        outline.push_str(word);
    } else {
        outline.extend(word.chars().map(|_| 'a'));
    }
    word.clear();
}
