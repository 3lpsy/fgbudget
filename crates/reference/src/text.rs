use fgbudget_categorizer::{clean, is_invisible};

use crate::ReferenceError;

pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_FILE_NAME_CHARS: usize = 255;
pub const MAX_TERMS: usize = 10;
pub const MAX_TERM_CHARS: usize = 60;
const MIN_TERM_CHARS: usize = 2;
const TEXT_EXTENSIONS: [&str; 3] = ["txt", "csv", "tsv"];

/// A document's text as kept: control and invisible characters removed, tabs kept, every
/// line break a `\n`, blank space at either end trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanText {
    pub text: String,
    pub chars: u32,
    pub lines: u32,
}

fn is_kept(c: char) -> bool {
    matches!(c, '\n' | '\t') || !(c.is_control() || is_invisible(c))
}

/// Cleans pasted or uploaded text. Too long is refused, never cut: a cut document would be
/// used as though it were whole.
pub fn clean_text(raw: &str, max_chars: usize) -> Result<CleanText, ReferenceError> {
    let unified = raw.replace("\r\n", "\n").replace('\r', "\n");
    let kept: String = unified.chars().filter(|c| is_kept(*c)).collect();
    let text = kept.trim().to_owned();
    if text.is_empty() {
        return Err(ReferenceError::Invalid("the text is empty"));
    }
    let chars = text.chars().count();
    if chars > max_chars {
        return Err(ReferenceError::TooLong(max_chars));
    }
    let lines = text.lines().count();
    Ok(CleanText {
        text,
        chars: u32::try_from(chars).unwrap_or(u32::MAX),
        lines: u32::try_from(lines).unwrap_or(u32::MAX),
    })
}

/// A title: one line, cleaned and cut. Refused when nothing is left.
pub fn clean_title(raw: &str) -> Result<String, ReferenceError> {
    let title = clean(raw, MAX_TITLE_CHARS);
    if title.is_empty() {
        return Err(ReferenceError::Invalid("a document needs a title"));
    }
    Ok(title)
}

/// An uploaded file's name, when it is a text, CSV or TSV file. Only the name is kept.
pub fn clean_file_name(raw: &str) -> Result<String, ReferenceError> {
    clean_upload_name(raw, false)
}

pub fn clean_upload_name(raw: &str, pdf_enabled: bool) -> Result<String, ReferenceError> {
    let name = clean(raw, MAX_FILE_NAME_CHARS);
    let extension = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match extension {
        Some(ext) if (pdf_enabled && ext == "pdf") || TEXT_EXTENSIONS.contains(&ext.as_str()) => {
            Ok(name)
        }
        _ => Err(ReferenceError::Invalid(if pdf_enabled {
            "choose a .txt, .csv, .tsv or .pdf file"
        } else {
            "only .txt, .csv and .tsv files are read"
        })),
    }
}

/// The words that bring a document into a question: lower case, 2 to 60 characters, at
/// most 10, each once, in the order given.
pub fn clean_terms(raw: &[String]) -> Result<Vec<String>, ReferenceError> {
    if raw.len() > MAX_TERMS {
        return Err(ReferenceError::Invalid(
            "a document has at most 10 context terms",
        ));
    }
    let mut terms: Vec<String> = Vec::with_capacity(raw.len());
    for term in raw {
        let term = clean(term, MAX_TERM_CHARS + 1).to_lowercase();
        let count = term.chars().count();
        if !(MIN_TERM_CHARS..=MAX_TERM_CHARS).contains(&count) {
            return Err(ReferenceError::Invalid(
                "a context term is 2 to 60 characters",
            ));
        }
        if !terms.contains(&term) {
            terms.push(term);
        }
    }
    Ok(terms)
}
