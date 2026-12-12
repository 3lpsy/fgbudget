use super::escape::{self, Escape, literal};

enum Atom {
    Char(u32),
    Set(&'static str, bool),
}

fn atom(chars: &[char], named: bool) -> Option<(Atom, usize)> {
    match *chars.first()? {
        '\\' => match escape::read(chars, true, named)? {
            (Escape::Char(code), used) => Some((Atom::Char(code), used)),
            (Escape::Set(body, negated), used) => Some((Atom::Set(body, negated), used)),
            (Escape::Backslash, used) => Some((Atom::Char('\\' as u32), used)),
            _ => None,
        },
        // JavaScript would see two code units here, each a member of its own.
        c if (c as u32) > 0xFFFF => None,
        c => Some((Atom::Char(c as u32), 1)),
    }
}

fn push(out: &mut String, atom: &Atom) {
    match atom {
        Atom::Char(code) => literal(out, *code),
        Atom::Set(body, false) => out.push_str(body),
        Atom::Set(body, true) => out.push_str(&format!("[^{body}]")),
    }
}

/// Translates the class that starts at `chars[0]`, a `[`. Returns the Rust text and the number
/// of characters read.
pub(super) fn translate(chars: &[char], named: bool) -> Option<(String, usize)> {
    let negated = chars.get(1) == Some(&'^');
    let mut at = if negated { 2 } else { 1 };
    let mut body = String::new();
    loop {
        if *chars.get(at)? == ']' {
            at += 1;
            break;
        }
        let (first, used) = atom(&chars[at..], named)?;
        at += used;
        let is_range = chars.get(at) == Some(&'-') && chars.get(at + 1).is_some_and(|c| *c != ']');
        if !is_range {
            push(&mut body, &first);
            continue;
        }
        let (second, used) = atom(&chars[at + 1..], named)?;
        at += 1 + used;
        match (&first, &second) {
            (Atom::Char(low), Atom::Char(high)) => {
                if low > high {
                    return None;
                }
                literal(&mut body, *low);
                body.push('-');
                literal(&mut body, *high);
            }
            // Beside `\d` and the like the hyphen is a member, not a range.
            _ => {
                push(&mut body, &first);
                literal(&mut body, '-' as u32);
                push(&mut body, &second);
            }
        }
    }
    let text = match (body.is_empty(), negated) {
        // `[]` matches nothing: an end of input with a character after it.
        (true, false) => "(?:$a)".to_owned(),
        (true, true) => "(?s:.)".to_owned(),
        (false, false) => format!("[{body}]"),
        (false, true) => format!("[^{body}]"),
    };
    Some((text, at))
}
