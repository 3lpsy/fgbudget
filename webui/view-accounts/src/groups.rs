//! A connection is not a bank: its accounts are shown by the institution each belongs to.
use fgbudget_webui_model::{Account, BankConnection, ProviderAccount};

/// What the accounts of no known institution stand under, beside ones that have one.
pub(crate) const OTHER: &str = "Other";

/// The accounts a connection feeds at one institution. Without a `title` they stand under
/// the connection itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BankGroup {
    pub key: String,
    pub title: Option<String>,
    pub accounts: Vec<Account>,
}

/// The accounts a bank offers at one institution, each with its place in the bank's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OfferedGroup {
    pub key: String,
    pub heading: Option<String>,
    pub rows: Vec<(usize, ProviderAccount)>,
}

/// An institution's line: its name and how many linked accounts are there.
pub(crate) fn institution_words(name: &str, account_count: usize) -> String {
    match account_count {
        1 => format!("{name}: 1 account"),
        count => format!("{name}: {count} accounts"),
    }
}

/// The accounts a connection feeds, one group per institution in the server's order. Those
/// whose institution is not known come last: under "Other", or alone without a line when the
/// connection knows no institution yet.
pub(crate) fn bank_groups(connection: &BankConnection, accounts: &[Account]) -> Vec<BankGroup> {
    let id = connection.id.as_str();
    let fed = || {
        accounts
            .iter()
            .filter(move |account| account.sync.connection_id.as_deref() == Some(id))
    };
    let is_known = |account: &&Account| {
        let name = account.sync.institution.as_deref();
        connection
            .institutions
            .iter()
            .any(|held| Some(held.name.as_str()) == name)
    };
    let mut groups: Vec<BankGroup> = connection
        .institutions
        .iter()
        .map(|held| BankGroup {
            key: held.name.clone(),
            title: Some(institution_words(
                &held.name,
                usize::try_from(held.account_count).unwrap_or(usize::MAX),
            )),
            accounts: fed()
                .filter(|account| account.sync.institution.as_deref() == Some(held.name.as_str()))
                .cloned()
                .collect(),
        })
        .collect();
    let rest: Vec<Account> = fed()
        .filter(|account| !is_known(account))
        .cloned()
        .collect();
    let has_known = !connection.institutions.is_empty();
    if !rest.is_empty() {
        groups.push(BankGroup {
            key: String::new(),
            title: has_known.then(|| institution_words(OTHER, rest.len())),
            accounts: rest,
        });
    }
    groups
}

/// The accounts a bank offers, by institution in the order the bank first names each. Those
/// with none come last under "Other"; when none has one there is a single group and no heading.
pub(crate) fn offered_groups(rows: &[ProviderAccount]) -> Vec<OfferedGroup> {
    let mut groups: Vec<OfferedGroup> = Vec::new();
    let mut rest: Vec<(usize, ProviderAccount)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Some(name) = row.institution.as_deref().filter(|name| !name.is_empty()) else {
            rest.push((index, row.clone()));
            continue;
        };
        match groups.iter_mut().find(|group| group.key == name) {
            Some(group) => group.rows.push((index, row.clone())),
            None => groups.push(OfferedGroup {
                key: name.to_owned(),
                heading: Some(name.to_owned()),
                rows: vec![(index, row.clone())],
            }),
        }
    }
    if !rest.is_empty() {
        let heading = (!groups.is_empty()).then(|| OTHER.to_owned());
        groups.push(OfferedGroup {
            key: String::new(),
            heading,
            rows: rest,
        });
    }
    groups
}
