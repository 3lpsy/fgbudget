use std::fmt;

use crate::Problem;

/// A user name or display name with where it was declared. One from the people file never
/// prints: its place there, such as `<household.users[0].user_name>`, stands for it.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonName {
    name: String,
    /// The people file and the field path inside it; `None` for a declaration file's name.
    source: Option<(String, String)>,
}

impl PersonName {
    /// A name a declaration file gives, which may be printed.
    pub fn public(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: None,
        }
    }

    pub(crate) fn private(name: String, file: &str, path: String) -> Self {
        Self {
            name,
            source: Some((file.to_owned(), path)),
        }
    }

    /// The name itself, for matching and storing. Never write it to a log or an error.
    pub fn as_str(&self) -> &str {
        &self.name
    }

    pub fn is_private(&self) -> bool {
        self.source.is_some()
    }

    /// A rule this name breaks, reported where it was written: `file` and `path` are the
    /// declaration file's, used unless the people file gave the name.
    pub(crate) fn problem(&self, file: &str, path: &str, message: impl Into<String>) -> Problem {
        let (file, path) = match &self.source {
            Some((file, path)) => (file.clone(), path.clone()),
            None => (file.to_owned(), path.to_owned()),
        };
        Problem {
            file,
            path,
            message: message.into(),
        }
    }
}

impl fmt::Display for PersonName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.source {
            Some((_, path)) => write!(f, "<{path}>"),
            None => write!(f, "{:?}", self.name),
        }
    }
}

// Derived output would print the name, and a declaration is debug-printed whole.
impl fmt::Debug for PersonName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
