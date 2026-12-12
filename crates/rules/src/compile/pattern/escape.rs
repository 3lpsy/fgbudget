/// What a backslash sequence stands for in a JavaScript pattern without the `u` flag.
pub(super) enum Escape {
    Char(u32),
    /// `\d`, `\w`, `\s` and their negations: the body of a class, and whether it is negated.
    Set(&'static str, bool),
    WordBoundary,
    NotWordBoundary,
    /// A lone backslash that stands for itself: `\c` before anything but a letter.
    Backslash,
}

pub(super) const DIGIT: &str = "0-9";
pub(super) const WORD: &str = "0-9A-Za-z_";
// JavaScript's WhiteSpace and LineTerminator, which is not Rust's `\s`.
pub(super) const SPACE: &str = "\\t\\n\\x0B\\x0C\\r \\x{A0}\\x{1680}\\x{2000}-\\x{200A}\\x{2028}\\x{2029}\\x{202F}\\x{205F}\\x{3000}\\x{FEFF}";

fn hex(chars: &[char], count: usize) -> Option<u32> {
    let digits = chars.get(..count)?;
    digits
        .iter()
        .try_fold(0, |value, c| Some(value * 16 + c.to_digit(16)?))
}

/// Reads the escape that starts at `chars[0]`, a backslash. Returns it with the number of
/// characters it takes, or `None` for a pattern fgbudget refuses. `named` says the pattern has
/// a named group, which turns `\k` into a back-reference.
pub(super) fn read(chars: &[char], in_class: bool, named: bool) -> Option<(Escape, usize)> {
    let c = *chars.get(1)?;
    let rest = &chars[2..];
    let one = |escape| Some((escape, 2));
    match c {
        'd' => one(Escape::Set(DIGIT, false)),
        'D' => one(Escape::Set(DIGIT, true)),
        'w' => one(Escape::Set(WORD, false)),
        'W' => one(Escape::Set(WORD, true)),
        's' => one(Escape::Set(SPACE, false)),
        'S' => one(Escape::Set(SPACE, true)),
        'b' if in_class => one(Escape::Char(8)),
        'b' => one(Escape::WordBoundary),
        'B' if !in_class => one(Escape::NotWordBoundary),
        't' => one(Escape::Char(9)),
        'n' => one(Escape::Char(10)),
        'v' => one(Escape::Char(11)),
        'f' => one(Escape::Char(12)),
        'r' => one(Escape::Char(13)),
        // `\0` is NUL; every other digit is a back-reference or an octal escape.
        '0' if !rest.first().is_some_and(char::is_ascii_digit) => one(Escape::Char(0)),
        '0'..='9' => None,
        'c' => match rest.first() {
            Some(letter) if letter.is_ascii_alphabetic() => {
                Some((Escape::Char(*letter as u32 % 32), 3))
            }
            _ => Some((Escape::Backslash, 1)),
        },
        'x' => Some(hex(rest, 2).map_or((Escape::Char('x' as u32), 2), |v| (Escape::Char(v), 4))),
        'u' => match hex(rest, 4) {
            // Half of a surrogate pair cannot be written in a Rust pattern.
            Some(0xD800..=0xDFFF) => None,
            Some(value) => Some((Escape::Char(value), 6)),
            None => one(Escape::Char('u' as u32)),
        },
        'k' if named => None,
        // Any other character stands for itself, letters included.
        other if (other as u32) <= 0xFFFF => one(Escape::Char(other as u32)),
        _ => None,
    }
}

/// A character written so that it means itself anywhere in a Rust pattern.
pub(super) fn literal(out: &mut String, code: u32) {
    match char::from_u32(code) {
        Some(c) if c.is_ascii_alphanumeric() => out.push(c),
        _ => out.push_str(&format!("\\x{{{code:X}}}")),
    }
}
