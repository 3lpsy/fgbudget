use chrono::{DateTime, Days, Utc};
use fgbudget_mail::{Outcome, State, messages_in_state, prune_contents, prune_refused};
use fgbudget_orm::DbConnection;

use crate::{Mail, MailIntakeError};

/// What one run for a budget's mail did: counts only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MailSummary {
    pub taken: u32,
    pub refused: u32,
    pub matched: u32,
    pub created: u32,
    pub waiting: u32,
    pub pending: u32,
    pub ignored: u32,
    /// Messages a step failed on; each was logged and the run went on.
    pub failed: u32,
    pub store_failures: u32,
}

impl MailSummary {
    fn count(&mut self, outcome: &Outcome) {
        match outcome {
            Outcome::Pending { .. } => self.pending += 1,
            Outcome::Matched { .. } => self.matched += 1,
            Outcome::Created { .. } => self.created += 1,
            Outcome::Attention { .. } => self.waiting += 1,
            Outcome::Ignored { .. } => self.ignored += 1,
        }
    }
}

impl Mail {
    /// One worker run for the budget mail goes to: take new mail in, read what is pending,
    /// oldest first, then match again what found no transaction. A store that cannot be
    /// listed fails the run once the rest was done; one message that fails is logged and
    /// skipped.
    pub async fn run(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<MailSummary, MailIntakeError> {
        let mut summary = MailSummary::default();
        let taken = self.take(file_id, at, &mut summary).await;
        let pending =
            messages_in_state(&self.db, file_id, State::Pending, self.settings.max_per_run).await?;
        let mut model_down = false;
        for message in pending {
            match self
                .process_one(file_id, &message.id, at, &mut model_down)
                .await
            {
                Ok(Some(outcome)) => summary.count(&outcome),
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(budget_id = %file_id, mail_id = %message.id, error = %error, "a received message could not be processed");
                    summary.failed += 1;
                }
            }
        }
        self.rematch(file_id, at, &mut summary).await?;
        taken?;
        Ok(summary)
    }
}

/// Retention for every budget's received mail: the text and kept files of messages older
/// than `retention_days`, and refused rows whole. It runs whether mail is on or not.
pub async fn prune_mail(
    db: &DbConnection,
    retention_days: u32,
    at: DateTime<Utc>,
) -> Result<u64, MailIntakeError> {
    let Some(cutoff) = at.checked_sub_days(Days::new(u64::from(retention_days))) else {
        return Ok(0);
    };
    Ok(prune_contents(db, cutoff).await? + prune_refused(db, cutoff).await?)
}
