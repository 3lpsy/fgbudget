use fgbudget_hlc::ClockError;
use fgbudget_sync_values::Value;

/// A `prefs` message that took effect: `metadata.json` key and its new value.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefChange {
    pub key: String,
    pub value: Value,
}

/// What a batch did. Every message is in exactly one of `duplicates` and `recorded`;
/// `superseded` and `deferred` are parts of `recorded`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Applied {
    /// Newly logged in `messages_crdt` and counted in the trie.
    pub recorded: usize,
    /// Already logged, or repeated within the batch: no effect at all.
    pub duplicates: usize,
    /// Older than the logged value of their cell: logged and counted, no cell changed.
    pub superseded: usize,
    /// Kept in `messages_pending`: unknown schema or value format, or a write SQLite refused.
    pub deferred: usize,
    /// Changes to `metadata.json`, in timestamp order with one entry per key. The caller
    /// mirrors `budgetName`; no client sends another key.
    pub prefs: Vec<PrefChange>,
    /// Why the clock did not take the batch's latest timestamp. The messages are applied all
    /// the same; a client would have refused the batch.
    pub clock_refused: Option<ClockError>,
}

impl Applied {
    /// The budget's new display name, if a message of the batch set one.
    pub fn budget_name(&self) -> Option<&str> {
        self.prefs.iter().find_map(|pref| match &pref.value {
            Value::String(name) if pref.key == "budgetName" => Some(name.as_str()),
            _ => None,
        })
    }

    pub(super) fn set_pref(&mut self, key: &str, value: &Value) {
        self.prefs.retain(|pref| pref.key != key);
        self.prefs.push(PrefChange {
            key: key.to_owned(),
            value: value.clone(),
        });
    }
}
