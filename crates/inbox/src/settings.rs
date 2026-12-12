use std::time::Duration;

use fgbudget_merge::Limits;
use fgbudget_writes::Tz;

/// How the inbox suggests and what it may do without asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxSettings {
    /// A suggestion at or above this confidence (0 to 100) is "high": the one-tap accept and
    /// the batch accept take it. Below it a person chooses.
    pub sure_confidence: u8,
    /// Apply a suggestion without asking. Off: every suggestion waits for a person.
    pub auto_apply: bool,
    /// The confidence an applied-without-asking suggestion needs.
    pub auto_confidence: u8,
    /// The most uncategorized transactions one maintenance run opens an item for or asks a
    /// model about again. Ones whose item is settled are passed over and do not count.
    pub max_per_run: u32,
    /// How many of a payee's last categorized transactions history looks at.
    pub history_window: u32,
    /// History suggests only from at least this many.
    pub history_min: u32,
    /// And only a category at least this share of them carry, in percent.
    pub history_share: u32,
    /// How many payee and category pairs from the budget a model is shown as examples.
    pub examples: u32,
    /// How often a model is asked again after a reply that is not the requested JSON.
    pub reply_retries: u32,
    /// The most transactions one request for suggestions names. Never above the minute's.
    pub suggest_max_items: u32,
    /// The most questions people's requests put to the model per budget and minute.
    pub suggest_per_minute: u32,
    /// How long a request for suggestions waits behind another one of its budget.
    pub suggest_wait: Duration,
    /// The zone "today" is taken in when an answer changes the budget.
    pub timezone: Tz,
    /// How far apart the two rows of a proposed transfer may be when `merge` links them.
    pub merge: Limits,
}

impl Default for InboxSettings {
    fn default() -> Self {
        Self {
            sure_confidence: 80,
            auto_apply: false,
            auto_confidence: 90,
            max_per_run: 50,
            history_window: 10,
            history_min: 3,
            history_share: 80,
            examples: 20,
            reply_retries: 2,
            suggest_max_items: 20,
            suggest_per_minute: 20,
            suggest_wait: Duration::from_secs(10),
            timezone: Tz::UTC,
            merge: Limits::default(),
        }
    }
}

impl InboxSettings {
    /// The most transactions one request may name: a larger one could never fit the minute.
    pub fn suggest_cap(&self) -> u32 {
        self.suggest_max_items.min(self.suggest_per_minute)
    }

    pub(crate) fn ensure_valid(&self) -> Result<(), &'static str> {
        if self.sure_confidence > 100 || self.auto_confidence > 100 {
            return Err("inbox confidences are 0 to 100");
        }
        if self.auto_confidence < self.sure_confidence {
            return Err("inbox auto-apply confidence must not be below the sure confidence");
        }
        if !(1..=500).contains(&self.max_per_run) {
            return Err("inbox maintenance looks at 1 to 500 transactions a run");
        }
        if !(1..=200).contains(&self.history_window) || !(1..=200).contains(&self.examples) {
            return Err("inbox history window and examples are 1 to 200");
        }
        if self.history_min == 0 || !(51..=100).contains(&self.history_share) {
            return Err("inbox history needs at least 1 example and a share of 51 to 100 percent");
        }
        if self.reply_retries > 5 {
            return Err("inbox asks a model again at most 5 times");
        }
        if !(1..=100).contains(&self.suggest_max_items) {
            return Err("a request for suggestions names 1 to 100 transactions");
        }
        if !(1..=600).contains(&self.suggest_per_minute) {
            return Err("suggestions are asked for 1 to 600 times a minute");
        }
        Ok(())
    }
}
