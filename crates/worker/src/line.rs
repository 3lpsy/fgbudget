//! What ties a run's log lines together, and the one line that closes it.

use std::time::Instant;

use fgbudget_inbox::Maintained;
use fgbudget_mail_intake::MailSummary;
use fgbudget_orm::bank_connection::Status;
use fgbudget_trace_context::{Operation, Unit};
use fgbudget_utils::next_request_id;

use crate::RunSummary;

/// The unit of one run of one budget: one trace with a span per step and per outbound call,
/// and one `run_id` on every line, which holds with trace export off.
pub(crate) fn run_unit(file_id: &str) -> Unit {
    Unit::new(Operation::WorkerRun)
        .with_budget(file_id)
        .with_run(&next_request_id())
}

/// The unit of a job that belongs to no one budget.
pub(crate) fn job_unit(operation: Operation) -> Unit {
    Unit::new(operation).with_run(&next_request_id())
}

impl RunSummary {
    /// A pass nobody asked for in which no step did anything.
    fn is_idle(&self, requested: bool) -> bool {
        !requested
            && self.syncs.is_empty()
            && self.duplicates_opened == 0
            && self.mail.is_none_or(|mail| mail == MailSummary::default())
            && self.inbox == Maintained::default()
            && self.recurring.is_none()
            && self.failed_steps == 0
    }

    /// One line a run, with each step's counts: what the banks gave, what the model was
    /// asked and what came of it, and what was stored. Counts only, never what a row says.
    pub(crate) fn log(&self, requested: bool, started: Instant) {
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        // Most passes find nothing due; at info they would be a line a poll for every budget.
        if self.is_idle(requested) {
            tracing::debug!(budget_id = %self.file_id, elapsed_ms, "worker run finished");
            return;
        }
        let syncs = &self.syncs;
        let syncs_failed = syncs
            .iter()
            .filter(|sync| sync.state != Status::Working)
            .count();
        let bank_added: usize = syncs.iter().map(|sync| sync.added.len()).sum();
        let bank_updated: u32 = syncs.iter().map(|sync| sync.updated).sum();
        let bank_transfers: u32 = syncs.iter().map(|sync| sync.transfers).sum();
        let bank_starting_balances: usize =
            syncs.iter().map(|sync| sync.starting_balances.len()).sum();
        let inbox = &self.inbox;
        tracing::info!(
            budget_id = %self.file_id,
            requested,
            elapsed_ms,
            syncs = syncs.len(),
            syncs_failed,
            bank_added,
            bank_updated,
            bank_transfers,
            bank_starting_balances,
            duplicates = self.duplicates_opened,
            inbox_opened = inbox.opened,
            inbox_applied = inbox.applied,
            inbox_closed = inbox.closed,
            suggestions_stored = inbox.suggested,
            model_asked = inbox.asked(),
            model_answered = inbox.answered,
            model_accepted = inbox.accepted,
            model_declined = inbox.declined,
            model_unfit = inbox.unfit,
            model_unusable = inbox.unusable,
            model_truncated = inbox.truncated,
            model_unanswered = inbox.unanswered,
            model_skipped = inbox.skipped,
            found = self.recurring.map(|kept| kept.scan.found),
            suggested = self.recurring.map(|kept| kept.scan.new),
            advanced = self.recurring.map(|kept| kept.advanced),
            failed_steps = self.failed_steps,
            "worker run finished"
        );
    }
}
