use chrono::{DateTime, Utc};
use fgbudget_mail_intake::MailSummary;

use crate::{Job, RunSummary, Worker};

impl Worker {
    /// The mail step of a run, for the budget mail goes to: new mail taken in, pending
    /// messages read. Old texts go in the daily prune, whatever the switch and target.
    pub(crate) async fn take_mail(&self, at: DateTime<Utc>, summary: &mut RunSummary) {
        let Some(mail) = &self.services.mail else {
            return;
        };
        match mail.target_file().await {
            Ok(Some(target)) if target == summary.file_id => {}
            Ok(Some(_)) => return,
            Ok(None) if mail.is_receiving() => return self.notify_no_mail_budget().await,
            Ok(None) => return,
            Err(error) => return self.failed(summary, Job::Mail, at, &error),
        }
        self.resolve_no_mail_budget().await;
        match mail.run(&summary.file_id, at).await {
            Ok(done) => {
                // A step that found nothing to do says so at debug, as an idle run does.
                if done == MailSummary::default() {
                    tracing::debug!(budget_id = %summary.file_id, "mail step finished");
                } else {
                    // Its own line: the run's closing line is at the field limit of one event.
                    tracing::info!(
                        budget_id = %summary.file_id,
                        taken = done.taken,
                        refused = done.refused,
                        matched = done.matched,
                        created = done.created,
                        waiting = done.waiting,
                        pending = done.pending,
                        ignored = done.ignored,
                        failed_messages = done.failed,
                        store_failures = done.store_failures,
                        "mail step finished"
                    );
                }
                summary.mail = Some(done);
                self.done_for(Job::Mail, &summary.file_id, at);
            }
            Err(error) => self.failed(summary, Job::Mail, at, &error),
        }
    }
}
