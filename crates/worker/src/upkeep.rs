use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_mail_intake::prune_mail;
use fgbudget_queries::prune_answered_inbox_items;
use fgbudget_trace_context::Operation;
use fgbudget_writes::local_day;

use crate::line::job_unit;
use crate::{Job, Worker, WorkerError};

/// What one prune of the old records removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pruned {
    pub inbox_items: u64,
    /// Merge records whose two transactions are both gone.
    pub merges: u64,
    /// Received messages whose text and files went, and refused ones removed whole.
    pub mail: u64,
}

impl Worker {
    /// Deletes the inbox items answered more than `records_max_age_days` ago, in every budget,
    /// the merge records that old whose transactions are both gone, and received mail past
    /// its retention, whether mail is on or not. What waits stays.
    pub async fn prune_records(&self, at: DateTime<Utc>) -> Result<Pruned, WorkerError> {
        let older_than = at - TimeDelta::days(i64::from(self.settings.records_max_age_days));
        // A budget that cannot be opened today keeps its records for another day.
        let merges = self.inbox().prune_merges(older_than, at).await;
        let merges = merges.unwrap_or_else(|error| {
            tracing::error!(error = %error, "merge records could not be pruned");
            0
        });
        let mail = prune_mail(&self.db, self.settings.mail_retention_days, at).await;
        let mail = mail.unwrap_or_else(|error| {
            tracing::error!(error = %error, "received mail past its retention could not be pruned");
            0
        });
        Ok(Pruned {
            inbox_items: prune_answered_inbox_items(&self.db, older_than).await?,
            merges,
            mail,
        })
    }

    /// Once per day of the configured zone. A failed day is reported and tried the next day.
    pub(crate) async fn prune_daily(&self, at: DateTime<Utc>) {
        let day = local_day(self.settings.timezone, at).to_string();
        if self.board().pruned_day.replace(day.clone()) == Some(day) {
            return;
        }
        let pruned = job_unit(Operation::WorkerPrune).run_result(self.prune_records(at));
        match pruned.await {
            Ok(pruned) => {
                if pruned != Pruned::default() {
                    tracing::info!(
                        inbox_items = pruned.inbox_items,
                        merges = pruned.merges,
                        pruned = pruned.mail,
                        "old records pruned"
                    );
                }
                self.done(Job::Prune, at);
            }
            Err(error) => self.report(Job::Prune, None, at, &error),
        }
    }
}
