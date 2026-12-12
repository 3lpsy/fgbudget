use std::fmt;
use std::path::Path;

use crate::ConfigError;

/// A secret file is one short line; anything longer is the wrong file.
const MAX_SECRET_BYTES: u64 = 4096;

/// A secret read from a file. Not printable: only `expose` gives the value.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

/// Reads the secret a setting's file holds, without the whitespace around it. `setting` names
/// the key in every error; the path and the content are never repeated.
pub fn read_secret_file(setting: &'static str, path: &Path) -> Result<Secret, ConfigError> {
    let unreadable = |_| ConfigError::new(format!("could not read {setting}"));
    let size = std::fs::metadata(path).map_err(unreadable)?.len();
    if size > MAX_SECRET_BYTES {
        return Err(ConfigError::new(format!("{setting} is too large")));
    }
    let text = std::fs::read_to_string(path).map_err(unreadable)?;
    let secret = text.trim();
    if secret.is_empty() || secret.chars().any(char::is_control) {
        return Err(ConfigError::new(format!(
            "{setting} must hold one line: the secret"
        )));
    }
    Ok(Secret(secret.to_owned()))
}
