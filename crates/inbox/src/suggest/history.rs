use std::collections::HashMap;

use crate::InboxSettings;
use crate::payload::StoredSuggestion;

/// What the budget's own history says: the category most of a payee's last categorized
/// transactions carry, when there are enough of them and they agree enough. `history` is
/// newest first. The confidence is the share that agrees, in percent.
pub(crate) fn from_history(
    history: &[String],
    names: &HashMap<String, String>,
    settings: &InboxSettings,
) -> Option<StoredSuggestion> {
    let seen = history.len();
    if seen < settings.history_min as usize {
        return None;
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for category in history {
        *counts.entry(category).or_default() += 1;
    }
    let (category, agreeing) = counts.into_iter().max_by_key(|(id, count)| (*count, *id))?;
    if agreeing * 100 < seen * settings.history_share as usize {
        return None;
    }
    let name = names.get(category)?;
    Some(StoredSuggestion {
        category_id: category.to_owned(),
        confidence: u8::try_from(agreeing * 100 / seen).unwrap_or(100),
        reason: format!("Filed under {name} {agreeing} of the last {seen} times"),
    })
}
