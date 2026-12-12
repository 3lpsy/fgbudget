use std::collections::BTreeMap;

use crate::ConfigError;
use crate::env::Env;
use crate::report::Shown;

const MAX_LINKS: usize = 50;
const MAX_NAME_CHARS: usize = 255;

/// Account links: a TOML table in the file, `bank account=budget account` pairs joined by
/// `;` in a variable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Links(BTreeMap<String, String>);

impl std::str::FromStr for Links {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut links = BTreeMap::new();
        for pair in value.split(';').filter(|pair| !pair.trim().is_empty()) {
            let (bank, budget) = pair.split_once('=').ok_or(())?;
            links.insert(bank.trim().to_owned(), budget.trim().to_owned());
        }
        Ok(Self(links))
    }
}

impl Shown for Links {
    fn shown(&self) -> String {
        let pair = |(bank, budget): (&String, &String)| format!("{bank}={budget}");
        self.0.iter().map(pair).collect::<Vec<_>>().join(";")
    }
}

fn is_name(name: &str) -> bool {
    (1..=MAX_NAME_CHARS).contains(&name.chars().count()) && !name.chars().any(char::is_control)
}

/// The configured links, in the order of the bank account's name.
pub(crate) fn links(
    env: &Env,
    file: Option<BTreeMap<String, String>>,
) -> Result<Vec<(String, String)>, ConfigError> {
    let refusal = || {
        ConfigError::new(
            "FGBUDGET_BANK_SYNC_LINKS must be at most 50 `bank account=budget account` pairs",
        )
    };
    let chosen = env
        .optional("FGBUDGET_BANK_SYNC_LINKS", file.map(Links))
        .map_err(|_| refusal())?;
    let list: Vec<(String, String)> = chosen
        .map(|links| links.0)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let is_list = list.len() <= MAX_LINKS
        && list
            .iter()
            .all(|(bank, budget)| is_name(bank) && is_name(budget));
    if is_list { Ok(list) } else { Err(refusal()) }
}
