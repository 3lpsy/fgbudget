use async_trait::async_trait;

use super::Outcome;
use crate::{
    Month, Page, PageRequest, RecurringCharge, RecurringCommitments, RecurringDecideInput,
    RecurringDecided, RecurringDetail, RecurringInput, RecurringItem, RecurringPatch,
    RecurringQuery, RecurringScan, RecurringSuggestion, RecurringSummary, RecurringUndo,
    RecurringUpcoming,
};

/// Subscriptions and bills over the budget's schedules. On a server with recurring items off
/// the reads answer empty (`enabled` false) and the writes are refused as a switched-off
/// feature; so is one item's read, which has no empty answer.
#[async_trait(?Send)]
pub trait RecurringApi {
    async fn recurring_breakdown(&self) -> Outcome<fgbudget_wire::RecurringBreakdownData>;
    async fn recurring_summary(&self) -> Outcome<RecurringSummary>;
    /// What still costs money first, then by next date, soonest first.
    async fn recurring_page(
        &self,
        query: RecurringQuery,
        page: PageRequest,
    ) -> Outcome<Page<RecurringItem>>;
    async fn recurring_item(&self, id: &str) -> Outcome<RecurringDetail>;
    /// The transactions linked to an item, newest first.
    async fn recurring_charges_page(
        &self,
        id: &str,
        page: PageRequest,
    ) -> Outcome<Page<RecurringCharge>>;
    /// What falls due in the next `days`, 1 to 90.
    async fn recurring_upcoming(&self, days: u32) -> Outcome<RecurringUpcoming>;
    /// What each category has committed to recurring items in `month`.
    async fn recurring_commitments(&self, month: Month) -> Outcome<RecurringCommitments>;
    async fn add_recurring(&self, input: RecurringInput) -> Outcome<RecurringDetail>;
    async fn update_recurring(&self, id: &str, patch: RecurringPatch) -> Outcome<RecurringDetail>;
    /// Deletes the item's schedule and rule; its transactions stay, no longer linked.
    async fn delete_recurring(&self, id: &str) -> Outcome<()>;
    /// The series waiting for a person, surest first.
    async fn recurring_suggestions_page(
        &self,
        page: PageRequest,
    ) -> Outcome<Page<RecurringSuggestion>>;
    async fn decide_recurring(&self, input: RecurringDecideInput) -> Outcome<RecurringDecided>;
    /// Takes a decision back, from the `undo` its answer carried.
    async fn undo_recurring(&self, undo: RecurringUndo) -> Outcome<RecurringDecided>;
    /// Looks for new series now.
    async fn scan_recurring(&self) -> Outcome<RecurringScan>;
}
