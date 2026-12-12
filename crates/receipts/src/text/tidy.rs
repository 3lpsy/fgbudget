use fgbudget_categorizer::clean;

/// Text with its line structure kept, and whether the cap cut it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tidied {
    pub(crate) text: String,
    pub(crate) is_truncated: bool,
}

/// Untrusted text made plain: each line loses its control and invisible characters and extra
/// spaces, blank lines go, and the whole stops at `max_chars`. A receipt reads line by line,
/// so the lines themselves stay.
pub(crate) fn tidy(text: &str, max_chars: usize) -> Tidied {
    let mut tidied = String::new();
    let mut remaining = max_chars;
    for line in text.lines() {
        let line = clean(line, usize::MAX);
        if line.is_empty() {
            continue;
        }
        // One more for the line break that joins it to the text so far.
        let needed = line.chars().count() + usize::from(!tidied.is_empty());
        if needed > remaining {
            return Tidied {
                text: tidied,
                is_truncated: true,
            };
        }
        if !tidied.is_empty() {
            tidied.push('\n');
        }
        tidied.push_str(&line);
        remaining -= needed;
    }
    Tidied {
        text: tidied,
        is_truncated: false,
    }
}
