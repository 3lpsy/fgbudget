use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::checks::{check_id, done};
use crate::validate::{invalid, validate_ids};
use crate::{BULK_HARD_MAX, RecurringCadence, RecurringStatus};

const MAX_NAME_CHARS: usize = 255;
const MAX_DATE_CHARS: usize = 10;

fn check_name(errors: &mut ValidationErrors, name: Option<&str>) {
    let is_bad = name.is_some_and(|name| {
        name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control)
    });
    if is_bad {
        errors.add("name", invalid("A name is at most 255 characters"));
    }
}

fn check_amounts(errors: &mut ValidationErrors, amounts: [Option<i64>; 3]) {
    let [amount, low, high] = amounts;
    if low.is_some() != high.is_some() {
        errors.add("amount_low", invalid("A range has both ends"));
    }
    if amount.is_some() && low.is_some() {
        errors.add("amount", invalid("Give one amount or a range, not both"));
    }
}

fn check_day(errors: &mut ValidationErrors, field: &'static str, day: Option<&str>) {
    if day.is_some_and(|day| day.len() != MAX_DATE_CHARS) {
        errors.add(field, invalid("A day is written YYYY-MM-DD"));
    }
}

/// `POST /recurring/items`: a new item. With `transaction_id` its payee, account, amount and
/// day come from that transaction, which is linked; with `suggestion_id` they come from that
/// open suggestion, whose transactions are linked and which is confirmed. Given fields win.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringItemStoreData {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub transaction_id: Option<String>,
    #[serde(default)]
    pub suggestion_id: Option<String>,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    pub cadence: Option<RecurringCadence>,
    /// Signed minor units: a payment is negative.
    #[serde(default)]
    pub amount: Option<i64>,
    #[serde(default)]
    pub amount_low: Option<i64>,
    #[serde(default)]
    pub amount_high: Option<i64>,
    /// A day the cadence falls on, `YYYY-MM-DD`.
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub set_aside: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_date: Option<bool>,
}

impl Validate for RecurringItemStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_name(&mut errors, self.name.as_deref());
        check_id(
            &mut errors,
            "transaction_id",
            self.transaction_id.as_deref(),
        );
        check_id(&mut errors, "suggestion_id", self.suggestion_id.as_deref());
        if self.transaction_id.is_some() && self.suggestion_id.is_some() {
            errors.add(
                "suggestion_id",
                invalid("Start from a transaction or a suggestion"),
            );
        }
        check_id(&mut errors, "payee_id", self.payee_id.as_deref());
        check_id(&mut errors, "account_id", self.account_id.as_deref());
        check_id(&mut errors, "category_id", self.category_id.as_deref());
        check_amounts(
            &mut errors,
            [self.amount, self.amount_low, self.amount_high],
        );
        check_day(&mut errors, "start", self.start.as_deref());
        if matches!(self.cadence, None | Some(RecurringCadence::Other)) {
            errors.add("cadence", invalid("Choose how often it recurs"));
        }
        done(errors)
    }
}

/// `PATCH /recurring/items/{id}`: only the fields given change. An empty `name` or
/// `category_id` clears it.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringItemUpdateData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadence: Option<RecurringCadence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_low: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_high: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_due: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_date: Option<bool>,
    /// `active`, `paused` or `cancelled`; `ended` is set in an Actual client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<RecurringStatus>,
}

impl Validate for RecurringItemUpdateData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_id(&mut errors, "payee_id", self.payee_id.as_deref());
        check_id(&mut errors, "account_id", self.account_id.as_deref());
        if self.payee_id.as_deref() == Some("") {
            errors.add("payee_id", invalid("Choose a payee"));
        }
        check_name(&mut errors, self.name.as_deref());
        check_id(&mut errors, "category_id", self.category_id.as_deref());
        check_amounts(
            &mut errors,
            [self.amount, self.amount_low, self.amount_high],
        );
        check_day(&mut errors, "next_due", self.next_due.as_deref());
        if self.cadence == Some(RecurringCadence::Other) {
            errors.add("cadence", invalid("Choose how often it recurs"));
        }
        if self.status == Some(RecurringStatus::Ended) {
            errors.add("status", invalid("An item is active, paused or cancelled"));
        }
        done(errors)
    }
}

/// What to do with several suggestions.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurringDecision {
    /// Make an item of each.
    Confirm,
    /// Never suggest them again.
    Dismiss,
}

/// `POST /recurring/suggestions/decide`.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringDecideData {
    pub ids: Vec<String>,
    pub action: RecurringDecision,
}

fn check_ids(errors: &mut ValidationErrors, field: &'static str, ids: &[String], least: usize) {
    if ids.len() < least || ids.len() > BULK_HARD_MAX {
        errors.add(field, invalid("Name at most 5000 at a time"));
    }
    if let Err(error) = validate_ids(ids) {
        errors.add(field, error);
    }
}

impl Validate for RecurringDecideData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_ids(&mut errors, "ids", &self.ids, 1);
        done(errors)
    }
}

/// What takes a decision back: the suggestions to reopen and the items it made.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecurringUndoData {
    pub suggestion_ids: Vec<String>,
    #[serde(default)]
    pub item_ids: Vec<String>,
    pub action: Option<RecurringDecision>,
}

impl Validate for RecurringUndoData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_ids(&mut errors, "suggestion_ids", &self.suggestion_ids, 1);
        check_ids(&mut errors, "item_ids", &self.item_ids, 0);
        if self.action.is_none() {
            errors.add("action", invalid("Say which decision to take back"));
        }
        done(errors)
    }
}

/// How a decision went: how many were done, which were left and why, and what undoes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurringDecideResultData {
    pub done: u32,
    /// Suggestions that were already decided or are not this budget's.
    pub skipped: Vec<String>,
    /// Null when nothing was done.
    pub undo: Option<RecurringUndoData>,
    /// Suggestions still waiting.
    pub suggestions: u32,
}

impl ResponsableData for RecurringDecideResultData {}
