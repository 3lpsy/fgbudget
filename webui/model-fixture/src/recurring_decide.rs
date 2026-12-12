//! Suggestions decided many at a time, taken back by the `undo` an answer carries, and a scan
//! that finds what the seed holds and invents nothing.
use std::collections::BTreeMap;

use crate::recurring_rows::{RecurringRow, SuggestionState, following};
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Id, RecurringDecideInput, RecurringDecided, RecurringDecision, RecurringScan,
    RecurringStatus, RecurringUndo,
};

/// The most ids one request may name.
const MOST_IDS: usize = 5_000;
const MOST_ID_CHARS: usize = 128;

fn ensure_ids(ids: &[Id], least: usize) -> Outcome {
    let is_counted = (least..=MOST_IDS).contains(&ids.len());
    let is_shaped = ids.iter().all(|id| {
        let length = id.chars().count();
        (1..=MOST_ID_CHARS).contains(&length) && !id.chars().any(char::is_control)
    });
    if is_counted && is_shaped {
        Ok(())
    } else {
        Err(BackendError::invalid("Name at most 5000 at a time"))
    }
}

impl State {
    fn is_open_suggestion(&self, id: &str) -> bool {
        let mut all = self.recurring_suggestions.iter();
        all.any(|row| row.suggestion.id == id && row.state == SuggestionState::Open)
    }

    /// The category most of the transactions carry, the greatest id on a tie as the server
    /// picks it.
    fn usual_series_category(&self, ids: &[Id]) -> Option<Id> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let linked = self.transactions.iter().filter(|row| ids.contains(&row.id));
        for category in linked.filter_map(|row| row.category_id.as_deref()) {
            *counts.entry(category).or_default() += 1;
        }
        let usual = counts.into_iter().max_by_key(|(id, count)| (*count, *id));
        usual.map(|(id, _)| id.to_owned())
    }

    /// Makes an item of an open suggestion, linked to the transactions it rests on; due on
    /// the date after its last charge.
    fn confirm(&mut self, id: &str) -> Option<Id> {
        let found = self
            .recurring_suggestions
            .iter()
            .find(|row| row.suggestion.id == id);
        let found = found?.suggestion.clone();
        let links = self.existing(&found.transaction_ids);
        let category = self.usual_series_category(&links);
        let (low, high) = (found.amount_low, found.amount_high);
        let (low, high) = if low == high {
            (found.amount, found.amount)
        } else {
            (low.min(high), low.max(high))
        };
        let item_id = self.new_id("rec");
        self.unlink(&links);
        self.recurring.push(RecurringRow {
            id: item_id.clone(),
            name: None,
            payee_id: Some(found.payee_id),
            account_id: Some(found.account_id),
            category_id: category,
            cadence: found.cadence,
            low,
            high,
            anchor: found.last,
            next_due: following(found.cadence, found.last, found.last),
            status: RecurringStatus::Active,
            set_aside: false,
            any_date: false,
            origin: "detected",
            made: clock().today,
            links,
            price_changes: Vec::new(),
        });
        Some(item_id)
    }

    fn move_suggestions(&mut self, ids: &[Id], moved: (SuggestionState, SuggestionState)) -> u32 {
        let (from, to) = moved;
        let mut moved = 0;
        for row in &mut self.recurring_suggestions {
            if row.state == from && ids.contains(&row.suggestion.id) {
                row.state = to;
                moved += 1;
            }
        }
        moved
    }

    /// One decision for several suggestions; what was already decided, or is unknown, is
    /// skipped and named.
    pub fn decide_recurring(&mut self, input: RecurringDecideInput) -> Outcome<RecurringDecided> {
        ensure_ids(&input.ids, 1)?;
        let (mut open, mut skipped): (Vec<Id>, Vec<Id>) = (Vec::new(), Vec::new());
        for id in &input.ids {
            if open.contains(id) || skipped.contains(id) {
                continue;
            }
            if self.is_open_suggestion(id) {
                open.push(id.clone());
            } else {
                skipped.push(id.clone());
            }
        }
        let (to, item_ids) = match input.action {
            RecurringDecision::Confirm => {
                let made: Vec<Id> = open.iter().filter_map(|id| self.confirm(id)).collect();
                (SuggestionState::Confirmed, made)
            }
            RecurringDecision::Dismiss => (SuggestionState::Dismissed, Vec::new()),
        };
        let done = self.move_suggestions(&open, (SuggestionState::Open, to));
        let undo = (!open.is_empty()).then_some(RecurringUndo {
            suggestion_ids: open,
            item_ids,
            action: Some(input.action),
        });
        Ok(RecurringDecided {
            done,
            skipped,
            undo,
            suggestions: self.open_suggestions(),
        })
    }

    /// Deletes the items a confirmation made and reopens the suggestions. An item that did
    /// not come from a suggestion is left alone.
    pub fn undo_recurring(&mut self, undo: RecurringUndo) -> Outcome<RecurringDecided> {
        ensure_ids(&undo.suggestion_ids, 1)?;
        ensure_ids(&undo.item_ids, 0)?;
        let unsaid = || BackendError::invalid("Say which decision to take back");
        let action = undo.action.ok_or_else(unsaid)?;
        let made = &undo.item_ids;
        self.recurring
            .retain(|row| !(row.origin == "detected" && made.contains(&row.id)));
        let from = match action {
            RecurringDecision::Confirm => SuggestionState::Confirmed,
            RecurringDecision::Dismiss => SuggestionState::Dismissed,
        };
        let done = self.move_suggestions(&undo.suggestion_ids, (from, SuggestionState::Open));
        Ok(RecurringDecided {
            done,
            skipped: Vec::new(),
            undo: None,
            suggestions: self.open_suggestions(),
        })
    }

    /// What a pass would find in the seed: the open suggestions, as the server counts no
    /// series an item covers or a person decided.
    pub fn scan_recurring(&self) -> RecurringScan {
        let open = self.open_suggestions();
        RecurringScan {
            found: open,
            new: 0,
            suggestions: open,
        }
    }
}
