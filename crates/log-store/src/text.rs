use fgbudget_logging::LogQuery;

/// The shortest text the trigram index can answer; anything shorter scans.
const INDEXED_CHARS: usize = 3;

/// The text to find, when there is any.
pub(crate) fn wanted(query: &LogQuery) -> Option<&str> {
    query.text.as_deref().filter(|text| !text.is_empty())
}

pub(crate) fn is_indexed(query: &LogQuery) -> bool {
    wanted(query).is_some_and(|text| text.chars().count() >= INDEXED_CHARS)
}

/// The text as one FTS5 phrase: found anywhere in the target, the message or the fields,
/// whatever the case.
pub(crate) fn phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// The text as a LIKE pattern that holds it anywhere, its own wildcards taken literally.
pub(crate) fn pattern(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len() + 2);
    escaped.push('%');
    for letter in text.chars() {
        if matches!(letter, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(letter);
    }
    escaped.push('%');
    escaped
}

/// Short text in every casing of its letters. LIKE folds only ASCII, so any other letter is
/// spelled lower and upper too: two letters make at most nine spellings.
pub(crate) fn spellings(text: &str) -> Vec<String> {
    let mut spellings = vec![String::new()];
    for letter in text.chars() {
        let forms = forms(letter);
        spellings = spellings
            .iter()
            .flat_map(|start| forms.iter().map(move |form| format!("{start}{form}")))
            .collect();
    }
    spellings
}

/// Only reversible case changes belong together; dotless i must never become ASCII I.
fn forms(letter: char) -> Vec<char> {
    let mut forms = vec![letter];
    if !letter.is_ascii() {
        let cased = [single(letter.to_lowercase()), single(letter.to_uppercase())];
        for form in cased.into_iter().flatten() {
            if form.to_lowercase().eq(letter.to_lowercase()) && !forms.contains(&form) {
                forms.push(form);
            }
        }
    }
    forms
}

fn single(mut letters: impl Iterator<Item = char>) -> Option<char> {
    let first = letters.next()?;
    letters.next().is_none().then_some(first)
}
