//! What the sheet's "Accept always" knows before it sends its one call: what the rules say about
//! each payee, and whether one payee would be given two categories.
use std::collections::HashMap;

use fgbudget_webui_component_inbox::{Clash, clash, is_move};
use fgbudget_webui_model::{BackendError, Id, InboxBulkAction, InboxItem, Rule};

/// A row "always" files: the item, its category and what the rules say about its payee.
pub(crate) type Seen = (InboxItem, Id, Clash);

/// Each filed row with what `rules` already say about its payee.
pub(crate) fn seen(filed: &[(InboxItem, Id)], rules: &[Rule]) -> Vec<Seen> {
    filed
        .iter()
        .map(|(item, category)| {
            let found = clash(rules, item.transaction.payee_id.as_deref(), category);
            (item.clone(), category.clone(), found)
        })
        .collect()
}

/// Whether some row ends with a rule that files its payee so from now on.
pub(crate) fn is_lasting(rows: &[Seen]) -> bool {
    rows.iter()
        .any(|(_, _, found)| !matches!(found, Clash::Other { .. }) || is_move(found))
}

/// The sheet's answer made lasting: the server also gives each payee its rule, in one write.
pub(crate) fn with_always(action: &InboxBulkAction) -> InboxBulkAction {
    match action {
        InboxBulkAction::Accept { .. } => InboxBulkAction::Accept { always: true },
        InboxBulkAction::Categorize { category_id, .. } => InboxBulkAction::Categorize {
            category_id: category_id.clone(),
            always: true,
        },
        other => other.clone(),
    }
}

/// Refuses an answer that would give one payee two lasting categories before it is sent, with
/// the payee's name. The server refuses it too: the rule could keep only one of them.
pub(crate) fn ensure_categories(rows: &[Seen]) -> Result<(), BackendError> {
    let mut chosen: HashMap<&str, &Id> = HashMap::new();
    for (item, category, _) in rows {
        let Some(payee) = item.transaction.payee_id.as_deref() else {
            continue;
        };
        if chosen
            .insert(payee, category)
            .is_some_and(|before| before != category)
        {
            let name = &item.transaction.payee_name;
            return Err(BackendError::invalid(format!(
                "{name} has items for two categories. Leave out one category's items, or file \
                 them without Accept always."
            )));
        }
    }
    Ok(())
}
