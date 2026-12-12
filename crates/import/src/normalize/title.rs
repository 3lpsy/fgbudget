use fgbudget_rules::is_js_space;

// Conjunctions, articles and prepositions upstream leaves in lower case inside a name.
const SMALL_WORDS: &[&str] = &[
    "a",
    "aboard",
    "about",
    "above",
    "across",
    "after",
    "against",
    "along",
    "amid",
    "among",
    "an",
    "and",
    "anti",
    "around",
    "as",
    "at",
    "before",
    "behind",
    "below",
    "beneath",
    "beside",
    "besides",
    "between",
    "beyond",
    "but",
    "by",
    "concerning",
    "considering",
    "despite",
    "down",
    "during",
    "except",
    "excepting",
    "excluding",
    "following",
    "for",
    "from",
    "in",
    "inside",
    "into",
    "like",
    "minus",
    "near",
    "nor",
    "of",
    "off",
    "on",
    "onto",
    "opposite",
    "or",
    "over",
    "past",
    "per",
    "plus",
    "regarding",
    "round",
    "save",
    "since",
    "so",
    "than",
    "the",
    "through",
    "to",
    "toward",
    "towards",
    "under",
    "underneath",
    "unlike",
    "until",
    "up",
    "upon",
    "versus",
    "via",
    "with",
    "within",
    "without",
    "yet",
];

// Spellings upstream restores after casing, in its order. A `.` stands for any character.
const SPELLINGS: &[&str] = &[
    "CLI",
    "API",
    "HTTP",
    "HTTPS",
    "JSX",
    "DNS",
    "URL",
    "CI",
    "CDN",
    "GitHub",
    "CSS",
    "JS",
    "JavaScript",
    "TypeScript",
    "HTML",
    "WordPress",
    "Next.js",
    "Node.js",
];

/// A character that can be part of a word: a digit or a letter of the Basic Multilingual Plane.
/// Upstream's table lists the ideograph and Hangul blocks by their end points only.
fn is_word_char(c: char) -> bool {
    let code = c as u32;
    let block = matches!(code, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7A3);
    let end_point = matches!(code, 0x3400 | 0x4DB5 | 0x4E00 | 0x9FC3 | 0xAC00 | 0xD7A3);
    c.is_ascii_digit() || (code <= 0xFFFF && c.is_alphabetic() && (!block || end_point))
}

fn is_lead_mark(c: char) -> bool {
    matches!(c, '.' | '(' | ')' | '!' | '?' | ';' | ':' | '"' | '-')
}

/// Where the word starts when a lead (start of text or a mark, with white space around) begins
/// at `at`: the index of its first letter.
fn after_lead(chars: &[char], at: usize) -> Option<usize> {
    let word_after = |from: usize| {
        let skipped = chars[from..]
            .iter()
            .take_while(|c| is_js_space(**c))
            .count();
        chars
            .get(from + skipped)
            .is_some_and(|c| is_word_char(*c))
            .then_some(from + skipped)
    };
    let is_mark = |index: usize| chars.get(index).is_some_and(|c| is_lead_mark(*c));
    let spaced = chars.get(at).is_some_and(|c| is_js_space(*c)) && is_mark(at + 1);
    spaced
        .then(|| word_after(at + 2))
        .flatten()
        .or_else(|| (at == 0).then(|| word_after(0)).flatten())
        .or_else(|| is_mark(at).then(|| word_after(at + 1)).flatten())
}

/// The end of a word whose first letter is at `first`: letters, apostrophes, letters.
fn word_end(chars: &[char], first: usize) -> usize {
    let run = |from: usize, test: fn(char) -> bool| {
        from + chars[from..].iter().take_while(|c| test(**c)).count()
    };
    let letters = run(first + 1, is_word_char);
    let apostrophes = run(letters, |c| c == '\u{2019}' || c == '\'');
    run(apostrophes, is_word_char)
}

fn capitalize(chars: &[char]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let (first, forced) = match after_lead(chars, at) {
            Some(first) => (first, true),
            None if is_word_char(chars[at]) => (at, false),
            None => {
                out.push(chars[at]);
                at += 1;
                continue;
            }
        };
        let end = word_end(chars, first);
        let word: String = chars[first..end].iter().collect();
        // A match that opens with a parenthesis is left as it is, and so is a small word
        // that no lead forces.
        let kept =
            matches!(chars[at], '(' | ')') || (!forced && SMALL_WORDS.contains(&word.as_str()));
        out.extend(&chars[at..first]);
        if kept {
            out.push_str(&word);
        } else {
            out.extend(chars[first].to_uppercase());
            out.extend(&chars[first + 1..end]);
        }
        at = end;
    }
    out
}

fn is_ascii_word(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// Replaces every whole-word, case-blind occurrence of `spelling` with it.
fn respell(chars: &[char], spelling: &str) -> Vec<char> {
    let wanted: Vec<char> = spelling.chars().collect();
    let is_at = |at: usize| {
        let Some(found) = chars.get(at..at + wanted.len()) else {
            return false;
        };
        let same = found.iter().zip(&wanted).all(|(c, w)| match w {
            '.' => !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'),
            _ => c.eq_ignore_ascii_case(w),
        });
        let before = at.checked_sub(1).and_then(|index| chars.get(index));
        // The spellings start and end with a word character, so both ends are boundaries
        // exactly when the neighbours are not word characters.
        same && !is_ascii_word(before) && !is_ascii_word(chars.get(at + wanted.len()))
    };
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    while at < chars.len() {
        if is_at(at) {
            out.extend(&wanted);
            at += wanted.len();
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    out
}

/// Upstream's `title`: lower-case everything, capitalize each word but the small ones, then
/// restore a few technical spellings.
pub(crate) fn title_case(name: &str) -> String {
    let lowered: Vec<char> = name.to_lowercase().chars().collect();
    let mut chars: Vec<char> = capitalize(&lowered).chars().collect();
    for spelling in SPELLINGS {
        chars = respell(&chars, spelling);
    }
    chars.into_iter().collect()
}
