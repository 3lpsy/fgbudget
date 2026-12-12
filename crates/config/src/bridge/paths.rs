use std::path::PathBuf;

use crate::ConfigError;
use crate::env::Env;

/// A path setting: environment, then file. An empty path is refused by its key's name.
pub(crate) fn path(
    env: &Env,
    key: &str,
    file: Option<PathBuf>,
) -> Result<Option<PathBuf>, ConfigError> {
    let path = env.optional(key, file)?;
    if path
        .as_ref()
        .is_some_and(|path| path.as_os_str().is_empty())
    {
        return Err(ConfigError::new(format!("{key} must not be empty")));
    }
    Ok(path)
}

/// A short text setting without control characters, such as a bucket or a model name.
pub(crate) fn word(
    env: &Env,
    key: &str,
    file: Option<String>,
) -> Result<Option<String>, ConfigError> {
    let Some(value) = env.optional(key, file)? else {
        return Ok(None);
    };
    let value = value.trim().to_owned();
    let is_word =
        (1..=255).contains(&value.chars().count()) && !value.chars().any(char::is_control);
    if !is_word {
        return Err(ConfigError::new(format!(
            "{key} must be 1 to 255 characters without control characters"
        )));
    }
    Ok(Some(value))
}
