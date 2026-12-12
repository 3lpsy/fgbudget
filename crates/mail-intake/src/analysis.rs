use chrono::{DateTime, Utc};
use fgbudget_inbox::{Draft, Question};
use fgbudget_mail::{Choice, Message};
use fgbudget_mail_read::Reading;
use fgbudget_writes::day_of;

use crate::Mail;

impl Mail {
    pub(crate) async fn categorize(
        &self,
        message: &Message,
        reading: &Reading,
        choice: &mut Choice,
        at: DateTime<Utc>,
    ) -> Option<u8> {
        let settings = &self.settings.analysis;
        if !settings.categorization_enabled
            || message.is_choice_personal
            || choice.category_id.is_some()
        {
            return None;
        }
        let Some(inbox) = &self.categorization else {
            return None;
        };
        let (Some(merchant), Some(amount), Some(date)) =
            (&reading.merchant, &reading.amount, &reading.date)
        else {
            return None;
        };
        let Ok(date) = day_of(date.value) else {
            return None;
        };
        let notes = reading
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let question = Question::Draft(Draft {
            payee: merchant.value.clone(),
            amount: amount.value,
            date,
            account: String::new(),
            notes: (!notes.is_empty()).then_some(notes),
        });
        let answer = inbox
            .suggest_in_background(&message.file_id, vec![question], at)
            .await;
        match answer {
            Ok(mut answers) => match answers.pop() {
                Some(Ok(proposal)) => {
                    let suggested = proposal.category_id.is_some();
                    choice.category_id = proposal.category_id;
                    tracing::info!(budget_id = %message.file_id, mail_id = %message.id, suggested, "mail categorization finished");
                    suggested.then_some(proposal.confidence)
                }
                _ => {
                    tracing::info!(budget_id = %message.file_id, mail_id = %message.id, outcome = "unanswered", "mail categorization finished");
                    None
                }
            },
            Err(_) => {
                tracing::warn!(budget_id = %message.file_id, mail_id = %message.id, "mail categorization unavailable");
                None
            }
        }
    }
}
