use chrono::{DateTime, Utc};
use fgbudget_mail::Message;
use fgbudget_mail_read::{Found, Input, ReadError, Reading, Source, patterns};
use fgbudget_mail_rules::Reader;
use fgbudget_writes::local_day;

use crate::{Mail, observe};

/// What asking the model came to, for a reading that still lacks an amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    /// Not asked: off, not wanted, or not needed.
    NotAsked,
    Answered,
    /// Out of reach or busy: the message is tried on a later run.
    Outage,
    /// It answered, and not usably.
    Failed,
}

fn person<T: Clone>(found: &Option<Found<T>>) -> Option<Found<T>> {
    found.clone().filter(|found| found.by == Source::Person)
}

// What a person corrected stays; everything else is read again.
fn corrected(reading: &Reading) -> Reading {
    Reading {
        merchant: person(&reading.merchant),
        amount: person(&reading.amount),
        date: person(&reading.date),
        order_number: None,
        lines: Vec::new(),
        extra: None,
    }
}

impl Mail {
    async fn reference_lines(
        &self,
        message: &Message,
        merchant: Option<&str>,
        reading: &Reading,
        received: chrono::NaiveDate,
        at: DateTime<Utc>,
    ) -> Vec<String> {
        let (Some(source), Some(merchant)) = (&self.reference, merchant) else {
            return Vec::new();
        };
        let today = local_day(self.settings.timezone, at);
        let amount = reading.amount.as_ref().map(|found| found.value);
        let date = reading.date.as_ref().map_or(received, |found| found.value);
        let request = fgbudget_reference::Lookup {
            payee: merchant.to_owned(),
            amount,
            date,
        };
        match source
            .for_budget(&self.budgets, &message.file_id, today, at, &[request])
            .await
        {
            Ok(picked) => picked.into_iter().flatten().map(|line| line.text).collect(),
            Err(error) => {
                tracing::warn!(budget_id = %message.file_id, error = %error, "mail reference context could not be read");
                Vec::new()
            }
        }
    }

    /// Reads a message with what the rule allows: patterns, then the model for what they
    /// missed. `model_down` stops asking the model for the rest of a run once it is out.
    pub(crate) async fn read(
        &self,
        message: &Message,
        text: Option<&str>,
        reader: Reader,
        at: DateTime<Utc>,
        model_down: &mut bool,
    ) -> (Reading, Model) {
        let Some(text) = text else {
            // The text is gone with retention: what was read before is all there is.
            observe::skipped(message, self.reader.as_ref(), "body_not_retained");
            return (message.reading.clone(), Model::NotAsked);
        };
        // Mail that is no forward came from the household, whose name is no merchant.
        let is_own = message.sender.is_some() && message.sender == message.forwarder;
        let received = local_day(self.settings.timezone, message.received_at);
        let input = Input {
            subject: &message.subject,
            sender: message.sender.as_deref().filter(|_| !is_own),
            sender_name: message.sender_name.as_deref().filter(|_| !is_own),
            text,
            received,
        };
        let mut reading = corrected(&message.reading);
        if reader.is_patterns() {
            reading.fill(patterns(&input));
        }
        if !reader.is_model() {
            observe::skipped(message, self.reader.as_ref(), "patterns_only");
            return (reading, Model::NotAsked);
        }
        let Some(model) = self.reader.as_ref() else {
            observe::skipped(message, None, "disabled");
            return (reading, Model::NotAsked);
        };
        if !reading.is_model_needed(text) {
            observe::skipped(message, Some(model), "reading_complete");
            return (reading, Model::NotAsked);
        }
        if *model_down {
            observe::skipped(message, Some(model), "batch_model_outage");
            return (reading, Model::Outage);
        }
        let merchant = reading
            .merchant
            .as_ref()
            .map(|found| found.value.as_str())
            .or(input.sender_name);
        let reference = self
            .reference_lines(message, merchant, &reading, received, at)
            .await;
        observe::started(message, model, 1);
        let mut answer = model.read_with_context(&input, &reference).await;
        observe::finished(message, model, 1, &answer);
        if answer.as_ref().is_err_and(ReadError::is_outage) {
            // Down only when an invented receipt goes unanswered too. Else the message is asked
            // once more, so one that stalls the model counts and cannot hold up the rest.
            observe::probe(message, model, "started");
            let answering = model.is_answering(received).await;
            observe::probe(
                message,
                model,
                if answering { "available" } else { "outage" },
            );
            if !answering {
                *model_down = true;
                return (reading, Model::Outage);
            }
            observe::started(message, model, 2);
            answer = model.read_with_context(&input, &reference).await;
            observe::finished(message, model, 2, &answer);
        }
        match answer {
            Ok(found) => {
                reading.fill(found);
                (reading, Model::Answered)
            }
            Err(_) => (reading, Model::Failed),
        }
    }
}
