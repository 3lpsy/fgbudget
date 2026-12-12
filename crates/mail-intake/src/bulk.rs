use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use fgbudget_mail::{IgnoredBy, Message, delete_messages, find_messages, set_ignored};
use fgbudget_queries::close_message_receipts;

use crate::pipeline::is_processable;
use crate::{Mail, MailIntakeError};

/// What a bulk action does to the named messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkAction {
    Ignore,
    Restore,
    Reprocess,
    Delete,
}

/// A named message left alone, and why, in words a person reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkSkip {
    pub id: String,
    pub reason: &'static str,
}

/// How a bulk action went. Messages read again in the background count as changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BulkDone {
    pub changed: u32,
    pub skipped: Vec<BulkSkip>,
}

fn skip(action: BulkAction, message: &Message) -> Option<&'static str> {
    match action {
        BulkAction::Ignore => {
            (!message.state.is_open()).then_some("Only waiting messages can be set aside")
        }
        BulkAction::Restore => (message.ignored_by != Some(IgnoredBy::Person))
            .then_some("Only a message a person set aside can be restored"),
        BulkAction::Reprocess => {
            (!is_processable(message)).then_some("This message is settled or kept nothing to read")
        }
        BulkAction::Delete => None,
    }
}

fn count(items: usize) -> u32 {
    u32::try_from(items).unwrap_or(u32::MAX)
}

impl Mail {
    /// One action over many messages. One message is read again at once; more are read in
    /// the background, one at a time, so no request waits on the model for each.
    pub async fn bulk(
        self: &Arc<Self>,
        file_id: &str,
        ids: &[String],
        action: BulkAction,
        at: DateTime<Utc>,
    ) -> Result<BulkDone, MailIntakeError> {
        let (mut taken, mut done) = self.sort_out(file_id, ids, action).await?;
        match action {
            BulkAction::Ignore | BulkAction::Restore => {
                let _writing = self.writing().await;
                let is_ignore = action == BulkAction::Ignore;
                done.changed = set_ignored(&self.db, &taken, is_ignore, at).await?;
            }
            BulkAction::Delete => {
                let _writing = self.writing().await;
                let ids: Vec<String> = taken.into_iter().map(|message| message.id).collect();
                done.changed = delete_messages(&self.db, file_id, &ids).await?;
                close_message_receipts(&self.db, file_id, &ids, None, at).await?;
            }
            BulkAction::Reprocess if taken.len() <= 1 => {
                let again = self.read_again(file_id, taken, at).await?;
                done.changed = again.changed;
                done.skipped.extend(again.skipped);
            }
            BulkAction::Reprocess => {
                let most = self.settings.max_per_run as usize;
                for message in taken.split_off(taken.len().min(most)) {
                    let reason = "Too many at once; read the rest again after";
                    done.skipped.push(BulkSkip {
                        id: message.id,
                        reason,
                    });
                }
                done.changed = count(taken.len());
                let (mail, file_id) = (Arc::clone(self), file_id.to_owned());
                tokio::spawn(async move {
                    if let Err(error) = mail.read_again(&file_id, taken, Utc::now()).await {
                        tracing::warn!(budget_id = %file_id, error = %error, "mail read again stopped");
                    }
                });
            }
        }
        tracing::info!(budget_id = %file_id, action = ?action, changed = done.changed, skipped = done.skipped.len(), "mail bulk action");
        Ok(done)
    }

    /// Reads the named messages again, one at a time, and waits for every one.
    pub async fn reprocess(
        &self,
        file_id: &str,
        ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<BulkDone, MailIntakeError> {
        let (taken, mut done) = self.sort_out(file_id, ids, BulkAction::Reprocess).await?;
        let again = self.read_again(file_id, taken, at).await?;
        done.changed = again.changed;
        done.skipped.extend(again.skipped);
        Ok(done)
    }

    // The messages the action takes, and the ids it leaves with why.
    async fn sort_out(
        &self,
        file_id: &str,
        ids: &[String],
        action: BulkAction,
    ) -> Result<(Vec<Message>, BulkDone), MailIntakeError> {
        let mut seen = HashSet::new();
        let ids: Vec<String> = ids
            .iter()
            .filter(|id| seen.insert(id.as_str()))
            .cloned()
            .collect();
        let found = find_messages(&self.db, file_id, &ids).await?;
        let mut done = BulkDone::default();
        let known: HashSet<&str> = found.iter().map(|message| message.id.as_str()).collect();
        for id in ids.iter().filter(|id| !known.contains(id.as_str())) {
            done.skipped.push(BulkSkip {
                id: id.clone(),
                reason: "Not found",
            });
        }
        let mut taken = Vec::new();
        for message in found {
            match skip(action, &message) {
                Some(reason) => done.skipped.push(BulkSkip {
                    id: message.id,
                    reason,
                }),
                None => taken.push(message),
            }
        }
        Ok((taken, done))
    }

    // One message that fails is skipped with why, as a worker run skips it; the rest are read.
    pub(crate) async fn read_again(
        &self,
        file_id: &str,
        taken: Vec<Message>,
        at: DateTime<Utc>,
    ) -> Result<BulkDone, MailIntakeError> {
        let mut done = BulkDone::default();
        let mut model_down = false;
        for message in taken {
            let read = self.process_one(file_id, &message.id, at, &mut model_down);
            let reason = match read.await {
                Ok(Some(_)) => {
                    done.changed += 1;
                    continue;
                }
                Ok(None) => "It changed meanwhile",
                Err(MailIntakeError::NotFound) => "Not found",
                Err(error) => {
                    tracing::warn!(budget_id = %file_id, mail_id = %message.id, error = %error, "a received message could not be read again");
                    "It could not be read again"
                }
            };
            done.skipped.push(BulkSkip {
                id: message.id,
                reason,
            });
        }
        Ok(done)
    }
}
