use std::collections::HashMap;
use std::path::Path;

use crate::ConfigError;
use crate::known::ensure_known;

const DOTENV_FILE: &str = ".env";
const PREFIX: &str = "FGBUDGET_";

/// The process environment over the `FGBUDGET_*` lines of a `.env` file. The file is read as
/// data: the process environment is never written, so reading it is safe on any thread.
#[derive(Debug, Default)]
pub struct Environment {
    dotenv: HashMap<String, String>,
}

impl Environment {
    /// Reads `.env` in the working directory when there is one, and refuses a `FGBUDGET_*`
    /// name, exported or in the file, that no setting reads.
    pub fn read() -> Result<Self, ConfigError> {
        let environment = Self::from_path(Path::new(DOTENV_FILE))?;
        let exported: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        environment.ensure_known(&exported)?;
        Ok(environment)
    }

    /// Refuses a mistyped setting among the exported variables or the file's lines, naming the
    /// nearest real one. A blank one counts as unset, as everywhere, and is let through.
    pub fn ensure_known(&self, exported: &[(String, String)]) -> Result<(), ConfigError> {
        let is_set = |(_, value): &&(String, String)| !value.trim().is_empty();
        let names = exported
            .iter()
            .filter(is_set)
            .map(|(name, _)| name.as_str());
        ensure_known(names, "in the environment")?;
        let lines = self
            .dotenv
            .iter()
            .filter(|(_, value)| !value.trim().is_empty());
        ensure_known(lines.map(|(name, _)| name.as_str()), "in the .env file")
    }

    /// A missing file is no settings; an unreadable or malformed one is an error.
    pub fn from_path(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        // dotenvy's own message quotes the offending line, so none of it is repeated.
        let invalid = |_| ConfigError::new("could not read the .env file: unreadable or bad line");
        let mut dotenv = HashMap::new();
        for line in dotenvy::from_path_iter(path).map_err(invalid)? {
            let (key, value) = line.map_err(invalid)?;
            if key.starts_with(PREFIX) {
                dotenv.insert(key, value);
            }
        }
        Ok(Self { dotenv })
    }

    /// A variable the process exports wins over the file's line of the same name.
    pub fn get(&self, key: &str) -> Option<String> {
        self.get_with(key, |key| std::env::var(key).ok())
    }

    pub(crate) fn get_with(
        &self,
        key: &str,
        process: impl Fn(&str) -> Option<String>,
    ) -> Option<String> {
        process(key).or_else(|| self.dotenv.get(key).cloned())
    }
}
