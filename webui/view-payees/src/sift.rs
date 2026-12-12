use fgbudget_webui_model::Payee;

/// The payees whose name holds `search`, whatever the case.
pub(crate) fn matching(payees: &[Payee], search: &str) -> Vec<Payee> {
    let needle = search.trim().to_lowercase();
    payees
        .iter()
        .filter(|payee| needle.is_empty() || payee.name.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

/// The line under a payee: how often it was used and when last, and its rule if it has one.
pub(crate) fn usage(payee: &Payee) -> String {
    let used = match (payee.transaction_count, payee.last_used) {
        (0, _) => "Not used yet".to_owned(),
        (1, Some(last)) => format!("1 transaction, {}", last.short()),
        (count, Some(last)) => format!("{count} transactions, last {}", last.short()),
        (count, None) => format!("{count} transactions"),
    };
    match &payee.rule_category_name {
        Some(category) => format!("{used}. Always {category}"),
        None => used,
    }
}

/// Why a name cannot be saved, if it cannot: empty, or another payee has it already.
pub(crate) fn name_problem(
    payees: &[Payee],
    own_id: Option<&str>,
    name: &str,
) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Some("Give the payee a name");
    }
    let is_taken = payees
        .iter()
        .any(|payee| Some(payee.id.as_str()) != own_id && payee.name.eq_ignore_ascii_case(name));
    is_taken.then_some("A payee has that name already")
}
