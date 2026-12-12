use chrono::{DateTime, Utc};
use fgbudget_activity_log::{Actor, Entry, codes, record};
use fgbudget_mail::{
    Choice, IgnoredBy, Message, Outcome, Reason, Settled, State, compiled_rules, fill_details,
    find_message, message_text, settle,
};
use fgbudget_mail_read::Reading;
use fgbudget_mail_rules::{Facts, Reader, Rule, pick};
use fgbudget_writes::local_day;

use crate::decide::Decided;
use crate::observe;
use crate::read::Model;
use crate::{Mail, MailIntakeError};

// What a rule chose, unless a person already did.
fn choice_of(message: &Message, rule: Option<&Rule>) -> Choice {
    if message.is_choice_personal {
        return message.choice.clone();
    }
    rule.map(|rule| Choice {
        payee_id: rule.actions.payee_id.clone(),
        category_id: rule.actions.category_id.clone(),
        account_id: rule.actions.account_id.clone(),
    })
    .unwrap_or_default()
}

/// A message the pipeline may take: waiting, pending, or set aside by a rule or a person.
pub(crate) fn is_processable(message: &Message) -> bool {
    message.state.is_open()
        || (message.state == State::Ignored && message.ignored_by != Some(IgnoredBy::Refused))
}

impl Mail {
    /// Runs one message through the rules, the readers and the budget. None when it is not
    /// one the pipeline takes, or a person changed it meanwhile.
    pub async fn process(
        &self,
        file_id: &str,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Outcome>, MailIntakeError> {
        let mut model_down = false;
        self.process_one(file_id, id, at, &mut model_down).await
    }

    pub(crate) async fn process_one(
        &self,
        file_id: &str,
        id: &str,
        at: DateTime<Utc>,
        model_down: &mut bool,
    ) -> Result<Option<Outcome>, MailIntakeError> {
        let message = find_message(&self.db, file_id, id).await?;
        let message = message.ok_or(MailIntakeError::NotFound)?;
        if !is_processable(&message) {
            observe::skipped(&message, self.reader.as_ref(), "message_settled");
            return Ok(None);
        }
        let text = message_text(&self.db, id).await?;
        let rules = compiled_rules(&self.db, file_id).await?;
        let recipients: Vec<String> = message.recipient.iter().cloned().collect();
        let facts = Facts::new(
            message.sender.as_deref(),
            message.forwarder.as_deref(),
            &recipients,
            &message.subject,
        );
        let rule = pick(&rules, &facts);
        let rule_id = rule.map(|rule| rule.id.clone());
        let mut choice = choice_of(&message, rule);
        if rule.is_some_and(|rule| rule.actions.ignore) {
            observe::skipped(&message, self.reader.as_ref(), "ignored_by_rule");
            let ignored = Outcome::Ignored {
                by: IgnoredBy::Rule,
            };
            let decided = Decided::only(ignored);
            return self
                .finish(&message, &message.reading, &choice, rule_id, decided, at)
                .await;
        }
        let reader = rule.map_or(Reader::Auto, |rule| rule.actions.reader);
        let received = local_day(self.settings.timezone, message.received_at);
        let (mut reading, model) = self
            .read(&message, text.as_deref(), reader, at, model_down)
            .await;
        let attempts = message.attempts;
        let Some(amount) = reading.amount.as_ref().map(|found| found.value) else {
            let waiting = |reason, attempts| Outcome::Attention {
                reason,
                candidates: Vec::new(),
                attempts,
            };
            let outcome = match model {
                Model::Outage => Outcome::Pending { attempts },
                Model::Failed if attempts + 1 >= self.settings.max_attempts => {
                    waiting(Reason::ModelFailed, attempts + 1)
                }
                Model::Failed => Outcome::Pending {
                    attempts: attempts + 1,
                },
                Model::NotAsked | Model::Answered => waiting(Reason::NoAmount, attempts),
            };
            return self
                .finish(
                    &message,
                    &reading,
                    &choice,
                    rule_id,
                    Decided::only(outcome),
                    at,
                )
                .await;
        };
        reading.settle_date(received);
        let auto_apply = self
            .categorize(&message, &reading, &mut choice, at)
            .await
            .is_some_and(|confidence| {
                self.settings.analysis.auto_apply
                    && confidence >= self.settings.analysis.auto_confidence
            });
        let _writing = self.writing().await;
        if !self.is_unchanged(&message).await? {
            return Ok(None);
        }
        let decided = self
            .decide(&message, &reading, amount, &choice, auto_apply, at)
            .await?;
        self.settle_held(&message, &reading, &choice, rule_id, decided, at)
            .await
    }

    async fn is_unchanged(&self, seen: &Message) -> Result<bool, MailIntakeError> {
        let now = find_message(&self.db, &seen.file_id, &seen.id).await?;
        Ok(now.is_some_and(|now| now.updated_at == seen.updated_at))
    }

    // Settles an outcome that needs no budget, under the write lock.
    async fn finish(
        &self,
        message: &Message,
        reading: &Reading,
        choice: &Choice,
        rule_id: Option<String>,
        decided: Decided,
        at: DateTime<Utc>,
    ) -> Result<Option<Outcome>, MailIntakeError> {
        let _writing = self.writing().await;
        self.settle_held(message, reading, choice, rule_id, decided, at)
            .await
    }

    // The write lock is held: writes the outcome, then the details and the wishes.
    pub(crate) async fn settle_held(
        &self,
        message: &Message,
        reading: &Reading,
        choice: &Choice,
        rule_id: Option<String>,
        decided: Decided,
        at: DateTime<Utc>,
    ) -> Result<Option<Outcome>, MailIntakeError> {
        let settled = Settled {
            reading,
            choice,
            rule_id: rule_id.as_deref(),
            outcome: decided.outcome.clone(),
            pending_proposal: decided.wish.is_some() && message.proposal_id.is_none(),
        };
        let key = (
            message.file_id.as_str(),
            message.id.as_str(),
            message.updated_at,
        );
        if !settle(&self.db, key, settled, at).await? {
            return Ok(None);
        }
        observe::settled(message, &decided.outcome);
        if let Some((transaction_id, text)) = &decided.details {
            fill_details(&self.db, &message.file_id, transaction_id, text, at).await?;
        }
        if let Outcome::Created { transaction_id } = &decided.outcome {
            let entry = Entry::new(
                &message.file_id,
                Actor::Mail,
                codes::MAIL_CREATED,
                transaction_id,
            );
            let entry = entry.with_detail(serde_json::json!({ "mail_id": message.id }));
            record(&self.db, entry, at).await;
        }
        let outcome = decided.outcome.clone();
        self.follow(message, reading, decided);
        Ok(Some(outcome))
    }
}
