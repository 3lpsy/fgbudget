use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_open_budgets::Registry;
use fgbudget_recurring_upkeep::Upkeep;
use fgbudget_trace_context::{Operation, operation_result};
use fgbudget_writes::now_of;

use crate::{Job, RunSummary, Worker};

/// The recurring pass a run takes, with the open budgets it takes it on.
pub struct RecurringStep {
    pub upkeep: Arc<Upkeep>,
    pub budgets: Arc<Registry>,
}

impl Worker {
    /// Whether this run takes the recurring pass: on request, after a sync brought rows, and
    /// otherwise once a day, so a missed bill is seen without new rows.
    fn is_recurring_due(&self, requested: bool, at: DateTime<Utc>, summary: &RunSummary) -> bool {
        let brought = summary
            .syncs
            .iter()
            .any(|sync| !sync.added.is_empty() || sync.updated > 0);
        let last = self.board().file_last(&summary.file_id, Job::Recurring);
        let is_stale = last.is_none_or(|(when, is_ok)| !is_ok || at - when >= TimeDelta::days(1));
        requested || brought || is_stale
    }

    pub(crate) async fn keep_recurring(
        &self,
        requested: bool,
        at: DateTime<Utc>,
        summary: &mut RunSummary,
    ) {
        let Some(step) = &self.services.recurring else {
            return;
        };
        if !self.is_recurring_due(requested, at, summary) {
            return;
        }
        let now = match now_of(self.settings.timezone, at) {
            Ok(now) => now,
            Err(error) => return self.failed(summary, Job::Recurring, at, &error),
        };
        let file_id = summary.file_id.clone();
        let pass = step
            .upkeep
            .keep_file(&self.db, &step.budgets, &file_id, (now, at));
        match operation_result(Operation::WorkerRecurring, pass).await {
            Ok(kept) => {
                summary.recurring = Some(kept);
                self.done_for(Job::Recurring, &file_id, at);
            }
            Err(error) => self.failed(summary, Job::Recurring, at, &error),
        }
    }
}
