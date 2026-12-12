use serde::{Deserialize, Serialize};

use super::{Id, RecurringCadence, RecurringStatus};
use crate::Date;

/// Which items a page lists: one status, a text to find in the name or payee, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecurringQuery {
    pub status: Option<RecurringStatus>,
    /// Blank narrows nothing.
    pub search: String,
}

/// A new item. From a transaction or a suggestion the server takes the payee, account,
/// amount and day from it; fields given here win. `cadence` is always given.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Id>,
    pub cadence: Option<RecurringCadence>,
    /// One amount, or both ends of a range, never both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_low: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_high: Option<i64>,
    /// A day the cadence falls on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Date>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_date: Option<bool>,
}

/// Only the fields given change. An empty `name` or `category_id` clears it. `status` is
/// active, paused or cancelled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadence: Option<RecurringCadence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_low: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_high: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_due: Option<Date>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_date: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<RecurringStatus>,
}

/// What to do with several suggestions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringDecision {
    /// Make an item of each.
    Confirm,
    /// Never suggest them again.
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDecideInput {
    pub ids: Vec<Id>,
    pub action: RecurringDecision,
}

/// What takes a decision back: the suggestions to reopen and the items it made.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringUndo {
    pub suggestion_ids: Vec<Id>,
    #[serde(default)]
    pub item_ids: Vec<Id>,
    pub action: Option<RecurringDecision>,
}

/// How a decision went: how many were done, which were left, and what undoes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDecided {
    pub done: u32,
    /// Suggestions already decided or not this budget's.
    pub skipped: Vec<Id>,
    /// None when nothing was done.
    pub undo: Option<RecurringUndo>,
    /// Suggestions still waiting.
    pub suggestions: u32,
}
