//! Mail that arrived before its transaction. A receipt is often mailed days before the bank
//! lists the purchase, so a message that found no transaction is matched again while a late
//! row may still come.

use chrono::{DateTime, Days, Utc};
use fgbudget_mail::{Message, Outcome, Reason, State, find_message, unmatched_since};
use fgbudget_writes::local_day;

use crate::{Mail, MailIntakeError, MailSummary};

/// How long after a message's match window a late transaction is still waited for: as far
/// back as a bank sync reads when it catches up.
const LATE_DAYS: u64 = 30;

fn is_waiting(message: &Message) -> bool {
    message.state == State::Attention && message.reason == Some(Reason::NoMatch)
}

impl Mail {
    /// Matches again the messages that found no transaction, without reading them again.
    /// Only a match is written: a message still without one is left exactly as it was, so a
    /// run that finds nothing new changes nothing and repeats nothing.
    pub(crate) async fn rematch(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
        summary: &mut MailSummary,
    ) -> Result<(), MailIntakeError> {
        let days = u64::from(self.settings.match_window_days) + LATE_DAYS;
        let Some(since) = at.checked_sub_days(Days::new(days)) else {
            return Ok(());
        };
        let most = self.settings.max_per_run;
        for message in unmatched_since(&self.db, file_id, since, most).await? {
            match self.rematch_one(&message, at).await {
                Ok(true) => summary.matched += 1,
                Ok(false) => {}
                Err(error) => {
                    tracing::warn!(budget_id = %file_id, mail_id = %message.id, error = %error, "a waiting message could not be matched again");
                    summary.failed += 1;
                }
            }
        }
        Ok(())
    }

    // True when the message is now matched. A message a person changed meanwhile is theirs.
    async fn rematch_one(
        &self,
        seen: &Message,
        at: DateTime<Utc>,
    ) -> Result<bool, MailIntakeError> {
        let _writing = self.writing().await;
        let now = find_message(&self.db, &seen.file_id, &seen.id).await?;
        let Some(message) = now.filter(is_waiting) else {
            return Ok(false);
        };
        let Some(amount) = message.reading.amount.as_ref().map(|found| found.value) else {
            return Ok(false);
        };
        let mut reading = message.reading.clone();
        reading.settle_date(local_day(self.settings.timezone, message.received_at));
        let choice = message.choice.clone();
        let decided = self
            .decide(&message, &reading, amount, &choice, false, at)
            .await?;
        if !matches!(decided.outcome, Outcome::Matched { .. }) {
            return Ok(false);
        }
        let rule_id = message.rule_id.clone();
        let settled = self
            .settle_held(&message, &reading, &choice, rule_id, decided, at)
            .await?;
        Ok(settled.is_some())
    }
}
