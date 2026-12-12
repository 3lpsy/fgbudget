use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

use fgbudget_actual_schedules::to_repr;
use fgbudget_notices::{codes, messages};
use fgbudget_recurring::Item;

/// The flags that file a notice: the key's kind, the notice's code and its sentence.
pub(crate) const FLAGGED: [(&str, &str, &str); 3] = [
    (
        "up",
        codes::RECURRING_PRICE_UP,
        messages::RECURRING_PRICE_UP,
    ),
    (
        "twice",
        codes::RECURRING_CHARGED_TWICE,
        messages::RECURRING_CHARGED_TWICE,
    ),
    (
        "missed",
        codes::RECURRING_MISSED,
        messages::RECURRING_MISSED,
    ),
];

/// What the last pass saw flagged, per budget: a notice is filed when a flag first shows,
/// not every pass it stands. Lost at a restart, which costs at most one notice.
#[derive(Debug, Default)]
pub(crate) struct FlagMemory(Mutex<HashMap<String, BTreeSet<String>>>);

impl FlagMemory {
    /// Remembers what is flagged now and answers the codes that are new since the last pass;
    /// none on the first pass of a budget.
    pub(crate) fn fresh(&self, file_id: &str, now: BTreeSet<String>) -> Vec<&'static str> {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(before) = seen.insert(file_id.to_owned(), now.clone()) else {
            return Vec::new();
        };
        let mut found: Vec<&'static str> = now
            .difference(&before)
            .filter_map(|key| code_of(key))
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

fn code_of(key: &str) -> Option<&'static str> {
    let kind = key.split(':').next()?;
    let found = FLAGGED.iter().find(|(name, _, _)| *name == kind);
    found.map(|(_, code, _)| *code)
}

/// One key per flag of an item, by the charge or date that raised it: the next price rise
/// of the same item is a new key.
pub(crate) fn flag_keys(items: &[Item]) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for item in items {
        let last = item.last_charge().map(|charge| charge.id.as_str());
        let last = last.unwrap_or_default();
        if item.flags.is_price_up {
            keys.insert(format!("up:{}:{last}", item.id));
        }
        if item.flags.is_charged_twice {
            keys.insert(format!("twice:{}:{last}", item.id));
        }
        if item.flags.is_missed {
            let due = item.next_due.map(to_repr).unwrap_or_default();
            keys.insert(format!("missed:{}:{due}", item.id));
        }
    }
    keys
}
