use serde::{Deserialize, Serialize};

use super::{Id, RecurringCadence, RecurringFlags};
use crate::{Date, Month};

/// The totals of a budget's recurring items. `enabled` is false, all zero, while the server
/// has recurring items off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringSummary {
    pub enabled: bool,
    /// What the active items cost in an average month and in a year, signed.
    pub monthly: i64,
    pub annual: i64,
    pub active: u32,
    pub paused: u32,
    pub cancelled: u32,
    pub ended: u32,
    /// Active items with a price increase, a double charge, a missed date or none seen.
    pub flagged: u32,
    pub due_7_count: u32,
    pub due_7_amount: i64,
    pub due_30_count: u32,
    pub due_30_amount: i64,
    /// Suggestions waiting for a person.
    pub suggestions: u32,
}

/// One occurrence that falls due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDue {
    pub item_id: Id,
    pub name: String,
    pub date: Date,
    pub amount: i64,
    pub category_id: Option<Id>,
    /// Its item's flags: why a late date is late.
    #[serde(default)]
    pub flags: RecurringFlags,
}

/// What falls due in the next `days`, soonest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringUpcoming {
    pub enabled: bool,
    pub days: u32,
    pub due: Vec<RecurringDue>,
}

/// A series found in the history, waiting for a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringSuggestion {
    pub id: Id,
    pub payee_id: Id,
    pub payee: Option<String>,
    pub account_id: Id,
    pub account: Option<String>,
    pub cadence: RecurringCadence,
    pub amount: i64,
    pub amount_low: i64,
    pub amount_high: i64,
    pub first: Date,
    pub last: Date,
    pub next_due: Date,
    /// 0 to 100: how well the dates fit.
    pub confidence: u8,
    pub missed_cycles: u32,
    pub price_steps: u32,
    pub annual: i64,
    pub monthly: i64,
    /// The transactions it rests on, oldest first.
    pub transaction_ids: Vec<Id>,
}

/// What one category has committed to recurring items in a month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCommitment {
    pub category_id: Id,
    /// Signed minor units.
    pub committed: i64,
    /// What is still due in the month, soonest first.
    pub due: Vec<RecurringDue>,
}

/// A month's commitments by category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringCommitments {
    pub enabled: bool,
    pub month: Month,
    pub categories: Vec<RecurringCommitment>,
}

impl RecurringCommitments {
    pub fn of(&self, category_id: &str) -> Option<&RecurringCommitment> {
        self.categories
            .iter()
            .find(|commitment| commitment.category_id == category_id)
    }
}

/// What a scan did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringScan {
    /// Series the pass suggests: none an item covers or a person decided, at most the limit.
    pub found: u32,
    /// Of those, the ones not suggested before.
    pub new: u32,
    /// Suggestions now waiting.
    pub suggestions: u32,
}
