use chrono::{DateTime, Utc};
use fgbudget_mail::{Correction, Message, Reason, State};
use fgbudget_writes::local_day;

use crate::{Mail, MailIntakeError};

// A waiting message given what it waited for: an amount it lacked, or an account.
fn is_answered(message: &Message, correction: &Correction) -> bool {
    if message.state != State::Attention {
        return false;
    }
    match message.reason {
        Some(Reason::NoAmount | Reason::ModelFailed) => correction.amount.is_some(),
        Some(Reason::NoAccount) => matches!(correction.account_id, Some(Some(_))),
        _ => false,
    }
}

impl Mail {
    /// A person's corrections, kept as theirs. A message that waited for the amount or the
    /// account they give is decided again as the pipeline decides, without being read again.
    pub async fn correct(
        &self,
        file_id: &str,
        id: &str,
        correction: Correction,
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let _writing = self.writing().await;
        let message = self.open_message(file_id, id).await?;
        let is_answered = is_answered(&message, &correction);
        correction.apply(&self.db, &message, at).await?;
        let message = self.open_message(file_id, id).await?;
        let amount = message.reading.amount.as_ref().map(|found| found.value);
        let Some(amount) = amount.filter(|_| is_answered) else {
            return Ok(message);
        };
        let mut reading = message.reading.clone();
        reading.settle_date(local_day(self.settings.timezone, message.received_at));
        let decided = self
            .decide(&message, &reading, amount, &message.choice, false, at)
            .await?;
        self.settle_person(&message, decided, at).await
    }
}
