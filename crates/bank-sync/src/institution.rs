use std::collections::BTreeMap;

pub use fgbudget_bank_sync_api::InstitutionCount;
use fgbudget_orm::bank_account_link;
pub use fgbudget_queries::BankInstitution as Institution;
use fgbudget_simplefin::{Account, Connection};

/// What a connection is called while no institution of its accounts is known.
pub(crate) const NEUTRAL_LABEL: &str = "SimpleFIN connection";
const MAX_LABEL_CHARS: usize = 255;

/// The institution of one account the bridge reports: version 1's `org`, else the name of
/// version 2's connection the account came through.
pub(crate) fn of_account(account: &Account, connections: &[Connection]) -> Option<Institution> {
    let of_org = account
        .org
        .as_ref()
        .and_then(|org| Institution::new(org.name.as_deref(), org.domain.as_deref()));
    of_org.or_else(|| {
        let id = account.conn_id.as_deref()?;
        let through = connections.iter().find(|one| one.conn_id == id)?;
        Institution::new(Some(through.name.as_str()), None)
    })
}

/// What a sync stores for a link from the account it read. Version 1's `org` names the bank
/// and its domain and always wins; version 2's connection gives a name alone, often with the
/// login's label, so it fills a link that has none and never replaces what `org` gave.
pub(crate) fn refreshed(
    link: &bank_account_link::Model,
    account: &Account,
    connections: &[Connection],
) -> Option<Institution> {
    let is_from_org = account
        .org
        .as_ref()
        .is_some_and(|org| Institution::new(org.name.as_deref(), org.domain.as_deref()).is_some());
    if !is_from_org && of_link(link).is_some() {
        return None;
    }
    of_account(account, connections)
}

/// The institution a link has stored, if a sync or the linking screen has read it.
pub(crate) fn of_link(link: &bank_account_link::Model) -> Option<Institution> {
    Institution::new(
        link.institution_name.as_deref(),
        link.institution_domain.as_deref(),
    )
}

/// The institutions of some links, by name and then domain. A link without one is in none.
pub(crate) fn counted<'a>(
    links: impl IntoIterator<Item = &'a bank_account_link::Model>,
) -> Vec<InstitutionCount> {
    let mut counts: BTreeMap<(String, Option<String>), u32> = BTreeMap::new();
    for found in links.into_iter().filter_map(of_link) {
        *counts.entry((found.name, found.domain)).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|((name, domain), account_count)| InstitutionCount {
            name,
            domain,
            account_count,
        })
        .collect()
}

/// A connection's name: its institutions' names, each once, in their order. A connection is
/// the bridge link and may reach several banks, so it is never named after one of them alone.
pub(crate) fn label(institutions: &[InstitutionCount]) -> Option<String> {
    let mut names: Vec<&str> = institutions.iter().map(|one| one.name.as_str()).collect();
    names.dedup();
    let label: String = names.join(", ").chars().take(MAX_LABEL_CHARS).collect();
    (!label.is_empty()).then_some(label)
}
