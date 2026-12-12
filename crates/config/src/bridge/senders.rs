use crate::ConfigError;
use crate::env::Env;
use crate::report::Shown;

const MAX_SENDERS: usize = 50;

/// One address list: a TOML array in the file, comma-separated in a variable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Senders(Vec<String>);

impl std::str::FromStr for Senders {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self(
            value
                .split(',')
                .map(|part| part.trim().to_owned())
                .collect(),
        ))
    }
}

impl Shown for Senders {
    fn shown(&self) -> String {
        self.0.join(",")
    }
}

/// An allowlist of senders under the variable `key`: at most 50 addresses.
pub(super) fn senders(
    env: &Env,
    key: &'static str,
    file: Option<Vec<String>>,
) -> Result<Vec<String>, ConfigError> {
    let list = env.optional(key, file.map(Senders))?;
    let list: Vec<String> = list.map(|list| list.0).unwrap_or_default();
    let is_list = list.len() <= MAX_SENDERS
        && list.iter().all(|address| {
            address.contains('@')
                && address.len() <= 254
                && !address.chars().any(char::is_whitespace)
        });
    if !is_list {
        return Err(ConfigError::new(format!(
            "{key} must be at most 50 email addresses"
        )));
    }
    Ok(list)
}
