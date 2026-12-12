//! The field dictionary against the workspace: every field a `tracing` macro names is in it,
//! and it lists nothing that is not logged.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fgbudget_logging::{FIELDS, RETIRED_FIELDS, is_denied_field};

/// Words no field is named with: what they would hold is a person's, or carries a credential.
const PERSONAL: &[&str] = &[
    "payee", "memo", "notes", "amount", "balance", "email", "name", "account", "url", "body",
    "address",
];

const MACROS: [&str; 7] = [
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "info_span",
    "debug_span",
];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The sources that run in the server: tests log what they like.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, found);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.ends_with("_tests.rs") {
            found.push(path);
        }
    }
}

/// The arguments of the macro call that opens at `start`, split at its top-level commas.
fn arguments(text: &[char], start: usize) -> Vec<String> {
    let (mut depth, mut in_string, mut at) = (1_u32, false, start);
    let (mut arguments, mut current) = (Vec::new(), String::new());
    while at < text.len() && depth > 0 {
        let letter = text[at];
        if in_string {
            current.push(letter);
            if letter == '\\' {
                at += 1;
                current.extend(text.get(at));
            } else if letter == '"' {
                in_string = false;
            }
        } else {
            match letter {
                '"' => {
                    in_string = true;
                    current.push(letter);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    current.push(letter);
                }
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth > 0 {
                        current.push(letter);
                    }
                }
                ',' if depth == 1 => arguments.push(std::mem::take(&mut current)),
                _ => current.push(letter),
            }
        }
        at += 1;
    }
    arguments.push(current);
    arguments
}

fn is_name(text: &str) -> bool {
    let mut letters = text.chars();
    let starts = letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    starts && letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '.')
}

/// The field an argument names: `name = value`, `%name`, `?name` or `name`. None for the
/// message; an error for anything this reader does not know.
fn field(argument: &str) -> Result<Option<String>, String> {
    let argument = argument.trim();
    if argument.is_empty() || argument.starts_with('"') {
        return Ok(None);
    }
    if let Some((name, _)) = argument.split_once('=') {
        let name = name.trim();
        if is_name(name) {
            return Ok(Some(name.to_owned()));
        }
    }
    let bare = argument.trim_start_matches(['%', '?']);
    if is_name(bare) {
        return Ok(Some(bare.to_owned()));
    }
    Err(argument.to_owned())
}

/// Every field named in the server's sources, with one file that names it.
fn logged() -> BTreeMap<String, String> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(crates_dir()).unwrap() {
        let source = entry.unwrap().path().join("src");
        if source.is_dir() {
            sources(&source, &mut files);
        }
    }
    assert!(files.len() > 100, "the walk found the workspace");
    let mut fields = BTreeMap::new();
    for file in files {
        let text: Vec<char> = std::fs::read_to_string(&file).unwrap().chars().collect();
        let whole: String = text.iter().collect();
        let shown = file.display().to_string();
        for name in MACROS {
            let opening = format!("tracing::{name}!(");
            for (byte, _) in whole.match_indices(&opening) {
                let start = whole[..byte].chars().count() + opening.chars().count();
                for argument in arguments(&text, start) {
                    match field(&argument) {
                        Ok(Some(field)) => drop(fields.insert(field, shown.clone())),
                        Ok(None) => {}
                        Err(unknown) => panic!("{shown}: unreadable log argument {unknown:?}"),
                    }
                }
            }
        }
    }
    fields
}

#[test]
fn dictionary_is_sorted_and_names_no_credential_or_retired_word() {
    let names: Vec<&str> = FIELDS.iter().map(|(name, _)| *name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(names, sorted, "sorted, each name once");
    for (name, meaning) in FIELDS {
        // A denied name is dropped before it is written: logging one logs nothing.
        assert!(!is_denied_field(name), "{name} would be redacted");
        assert!(!RETIRED_FIELDS.contains(name), "{name} is retired");
        assert!(!meaning.is_empty(), "{name} has no meaning");
        // What a budget's rows say has no field at any level: ids and counts stand for it.
        for word in PERSONAL {
            let is_personal = name.split('_').any(|part| part == *word);
            assert!(!is_personal, "{name} would carry personal data");
        }
    }
}

#[test]
fn dictionary_holds_every_field_the_sources_log_and_no_other() {
    let logged = logged();
    let known: BTreeSet<&str> = FIELDS.iter().map(|(name, _)| *name).collect();
    let unknown: Vec<String> = logged
        .iter()
        .filter(|(name, _)| !known.contains(name.as_str()))
        .map(|(name, file)| format!("{name} in {file}"))
        .collect();
    assert!(unknown.is_empty(), "not in the dictionary: {unknown:?}");
    let unused: Vec<&&str> = known
        .iter()
        .filter(|name| !logged.contains_key(**name))
        .collect();
    assert!(
        unused.is_empty(),
        "in the dictionary, logged nowhere: {unused:?}"
    );
}

#[test]
fn dictionary_is_what_the_logging_document_prints() {
    // The document is outside what CI copies in; a checkout has it and is checked.
    let document = crates_dir().join("../docs/internal/LOGGING.md");
    let Ok(document) = std::fs::read_to_string(document) else {
        return;
    };
    for (name, meaning) in FIELDS {
        let row = format!("| `{name}` | {meaning} |");
        assert!(document.contains(&row), "LOGGING.md lacks the row {row}");
    }
    let table = document.split("## Fields").nth(1).unwrap_or_default();
    let table = table.split("\n## ").next().unwrap_or_default();
    let rows = table.lines().filter(|line| line.starts_with("| `"));
    assert_eq!(rows.count(), FIELDS.len(), "LOGGING.md has a row too many");
}
