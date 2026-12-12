use std::collections::BTreeMap;
use std::path::Path;

use super::model::{Amount, Declaration};
use super::source::{DeclarationFile, PeopleFile};
use super::validate::validate;
use crate::{DeclaredError, Problem};

const EXTENSION: &str = "toml";

/// One declared budget with the amounts given for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredBudget {
    /// The file it was read from, for messages.
    pub file: String,
    pub declaration: Declaration,
    /// Category key to this month's amount.
    pub amounts: BTreeMap<String, Amount>,
}

/// Every declared budget, validated, in file name order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Declarations {
    pub budgets: Vec<DeclaredBudget>,
}

/// Budget key, then category key, then the amount.
type AmountsFile = BTreeMap<String, BTreeMap<String, Amount>>;

impl Declarations {
    /// Parses and validates declarations from text: `(file name, content)` per budget, then
    /// the amounts file and the people file. Every broken rule is reported, not only the first.
    pub fn parse(
        files: &[(String, String)],
        amounts: Option<(&str, &str)>,
        people: Option<(&str, &str)>,
    ) -> Result<Self, DeclaredError> {
        let mut problems = Vec::new();
        let mut written = Vec::new();
        for (file, text) in files {
            match toml::from_str::<DeclarationFile>(text) {
                Ok(declaration) => written.push((file.clone(), declaration)),
                Err(error) => problems.push(Problem {
                    file: file.clone(),
                    path: line_of(text, &error),
                    message: error.message().to_owned(),
                }),
            }
        }
        // toml's message can quote the text, and the text of these two files is private.
        let (amounts_name, mut given) = private::<AmountsFile>(
            amounts,
            "expected [budget key] tables of category key = whole amount",
            &mut problems,
        );
        let before = problems.len();
        let (people_name, people) = private::<PeopleFile>(
            people,
            "expected [budget key] tables of owner, members and users (user_name, \
             display_name, role ADMIN or BASIC)",
            &mut problems,
        );
        let is_people_read = problems.len() == before;
        for key in people.keys() {
            if !written
                .iter()
                .any(|(_, declaration)| declaration.key == *key)
            {
                problems.push(Problem {
                    file: people_name.to_owned(),
                    path: key.clone(),
                    message: "no declared budget has this key".to_owned(),
                });
            }
        }
        let mut parsed = Vec::with_capacity(written.len());
        // Budgets without an owner: their amounts are not of an unknown budget.
        let mut ownerless = Vec::new();
        for (file, declaration) in written {
            let key = declaration.key.clone();
            let theirs = people.get(&key).cloned();
            // Without a readable people file nobody can say which people a budget lacks.
            let mut unjudged = Vec::new();
            let found = if is_people_read {
                &mut problems
            } else {
                &mut unjudged
            };
            match declaration.merge(&file, people_name, theirs, found) {
                Some(declaration) => parsed.push((file, declaration)),
                None => ownerless.push(key),
            }
        }
        problems.extend(validate(&parsed, amounts_name, &given, &ownerless));
        if !problems.is_empty() {
            return Err(DeclaredError::Invalid(problems));
        }
        let budgets = parsed.into_iter().map(|(file, declaration)| {
            let amounts = given.remove(&declaration.key).unwrap_or_default();
            DeclaredBudget {
                file,
                declaration,
                amounts,
            }
        });
        Ok(Self {
            budgets: budgets.collect(),
        })
    }
}

/// Reads a private file, `(name, text)`: a failure is reported by its line and `expected`,
/// never by toml's own words. Returns the file's name with what it holds.
fn private<'a, T: serde::de::DeserializeOwned + Default>(
    file: Option<(&'a str, &str)>,
    expected: &str,
    problems: &mut Vec<Problem>,
) -> (&'a str, T) {
    let Some((name, text)) = file else {
        return ("", T::default());
    };
    let read = toml::from_str::<T>(text).unwrap_or_else(|error| {
        problems.push(Problem {
            file: name.to_owned(),
            path: line_of(text, &error),
            message: expected.to_owned(),
        });
        T::default()
    });
    (name, read)
}

fn line_of(text: &str, error: &toml::de::Error) -> String {
    let line = error
        .span()
        .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
    line.map_or_else(String::new, |line| format!("line {line}"))
}

fn unreadable(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> DeclaredError {
    let what = what.into();
    move |source| DeclaredError::Read { what, source }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// A file outside the directory, as `(name, text)`. `what` names it without its path.
async fn read_beside(
    path: Option<&Path>,
    what: &str,
) -> Result<Option<(String, String)>, DeclaredError> {
    let Some(path) = path else {
        return Ok(None);
    };
    let text = tokio::fs::read_to_string(path).await;
    Ok(Some((file_name(path), text.map_err(unreadable(what))?)))
}

/// Reads every `*.toml` of `dir`, one budget each, and the optional amounts and people files,
/// and validates them together. Other files in the directory are ignored.
pub async fn load(
    dir: &Path,
    amounts_file: Option<&Path>,
    people_file: Option<&Path>,
) -> Result<Declarations, DeclaredError> {
    let mut entries = tokio::fs::read_dir(dir)
        .await
        .map_err(unreadable("the declared directory"))?;
    let mut paths = Vec::new();
    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(unreadable("the declared directory"))?
    {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == EXTENSION) && path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();
    let mut files = Vec::with_capacity(paths.len());
    for path in &paths {
        let name = file_name(path);
        let text = tokio::fs::read_to_string(path).await;
        files.push((name.clone(), text.map_err(unreadable(name))?));
    }
    let amounts = read_beside(amounts_file, "the declared amounts file").await?;
    let people = read_beside(people_file, "the declared people file").await?;
    Declarations::parse(&files, as_pair(amounts.as_ref()), as_pair(people.as_ref()))
}

fn as_pair(file: Option<&(String, String)>) -> Option<(&str, &str)> {
    file.map(|(name, text)| (name.as_str(), text.as_str()))
}
