use chrono::{DateTime, Duration, Utc};
use fgbudget_mail::{Inserted, Message, NewAttachment, NewMessage, find_message, insert_message};
use fgbudget_receipts::message::{Email, Head, SenderPolicy, admit, head, parse};
use fgbudget_receipts::store::{Outcome as Finished, StoreError};

use crate::{Mail, MailIntakeError, MailSummary};

/// How far before its arrival a message's own date is believed.
const DATE_TRUST_DAYS: i64 = 7;

// The message's own date when it is plausible, else the moment it was taken in.
fn received(email: &Email, at: DateTime<Utc>) -> DateTime<Utc> {
    email
        .date
        .filter(|date| *date <= at && *date >= at - Duration::days(DATE_TRUST_DAYS))
        .unwrap_or(at)
}

fn kept(file_id: &str, key: &str, email: Email, at: DateTime<Utc>) -> NewMessage {
    let from = email.head.from.as_ref();
    let forwarded = email.forwarded.as_ref();
    let attachments = email.attachments.iter().map(|attachment| NewAttachment {
        name: attachment
            .name
            .clone()
            .unwrap_or_else(|| "attachment".to_owned()),
        content_type: attachment.content_type.clone(),
        size: u64::try_from(attachment.size).unwrap_or(u64::MAX),
        bytes: attachment.bytes.clone(),
    });
    NewMessage {
        file_id: file_id.to_owned(),
        object_key: Some(key.to_owned()),
        message_id: email.message_id.clone(),
        received_at: received(&email, at),
        sender: forwarded
            .and_then(|forwarded| forwarded.sender.clone())
            .or_else(|| from.map(|from| from.address.clone())),
        sender_name: forwarded
            .and_then(|forwarded| forwarded.sender_name.clone())
            .or_else(|| from.and_then(|from| from.name.clone())),
        forwarder: from.map(|from| from.address.clone()),
        recipient: email.to.first().cloned(),
        subject: forwarded
            .and_then(|forwarded| forwarded.subject.clone())
            .unwrap_or_else(|| email.subject.clone()),
        text: email.body.text.clone(),
        attachments: attachments.collect(),
        is_refused: false,
    }
}

// Who tried and when; nothing the message says.
fn refused(file_id: &str, key: &str, head: Option<&Head>, at: DateTime<Utc>) -> NewMessage {
    NewMessage {
        file_id: file_id.to_owned(),
        object_key: Some(key.to_owned()),
        message_id: None,
        received_at: at,
        sender: head
            .and_then(|head| head.from.as_ref())
            .map(|from| from.address.clone()),
        sender_name: None,
        forwarder: None,
        recipient: None,
        subject: String::new(),
        text: String::new(),
        attachments: Vec::new(),
        is_refused: true,
    }
}

impl Mail {
    // Judged by its headers alone: mail from a stranger is never parsed further.
    fn judge(
        &self,
        file_id: &str,
        key: &str,
        raw: &[u8],
        policy: &SenderPolicy,
        at: DateTime<Utc>,
    ) -> NewMessage {
        let limits = &self.settings.limits;
        match head(raw, limits) {
            Ok(head) if admit(&head, policy).is_ok() => match parse(raw, limits) {
                Ok(email) => kept(file_id, key, email, at),
                Err(_) => refused(file_id, key, Some(&head), at),
            },
            Ok(head) => refused(file_id, key, Some(&head), at),
            Err(_) => refused(file_id, key, None, at),
        }
    }

    /// Takes up to `max_per_run` objects from the store into a budget as pending messages.
    /// An object that cannot be read now stays for the next run; one refused is moved aside.
    pub(crate) async fn take(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
        summary: &mut MailSummary,
    ) -> Result<(), MailIntakeError> {
        let Some(inbound) = &self.inbound else {
            return Ok(());
        };
        let listing = inbound.store.list().await?;
        for object in listing
            .objects
            .into_iter()
            .take(self.settings.max_per_run as usize)
        {
            let new = match inbound.store.get(&object.key).await {
                Ok(raw) => self.judge(file_id, &object.key, &raw, &inbound.policy, at),
                Err(StoreError::TooLarge(_)) => refused(file_id, &object.key, None, at),
                Err(StoreError::NotFound) => continue,
                Err(error) => {
                    tracing::warn!(budget_id = %file_id, error = %error, "a mail object could not be read; it is tried again");
                    summary.store_failures += 1;
                    continue;
                }
            };
            let is_refused = new.is_refused;
            if let Inserted::New(_) = insert_message(&self.db, new, at).await? {
                if is_refused {
                    summary.refused += 1
                } else {
                    summary.taken += 1
                }
            }
            let finished = if is_refused {
                Finished::Rejected
            } else {
                Finished::Processed
            };
            // Kept already: a later run that lists it again finds it known and finishes it.
            if let Err(error) = inbound.store.finish(&object.key, finished).await {
                tracing::warn!(budget_id = %file_id, error = %error, "a mail object could not be moved aside");
                summary.store_failures += 1;
            }
        }
        Ok(())
    }

    /// A message a person pasted, read at once like mail that arrived.
    pub async fn paste(
        &self,
        file_id: &str,
        (subject, sender, text): (&str, Option<&str>, &str),
        at: DateTime<Utc>,
    ) -> Result<Message, MailIntakeError> {
        let new = NewMessage {
            file_id: file_id.to_owned(),
            object_key: None,
            message_id: None,
            received_at: at,
            sender: sender.map(|sender| sender.trim().to_lowercase()),
            sender_name: None,
            forwarder: None,
            recipient: None,
            subject: one_line(subject),
            text: text.to_owned(),
            attachments: Vec::new(),
            is_refused: false,
        };
        let id = match insert_message(&self.db, new, at).await? {
            Inserted::New(id) | Inserted::Known(id) => id,
        };
        self.process(file_id, &id, at).await?;
        find_message(&self.db, file_id, &id)
            .await?
            .ok_or(MailIntakeError::NotFound)
    }
}

// A subject is one line of text, as the parser leaves a received one.
fn one_line(subject: &str) -> String {
    subject.split_whitespace().collect::<Vec<_>>().join(" ")
}
