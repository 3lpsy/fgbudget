//! What a person does with received messages: make or take back their transactions, set
//! them aside, read them again, delete them; and the mail account and transactions' details.
use crate::mail_rows::{MailRow, stamp};
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Id, MAX_DETAILS_CHARS, MailBulkAction, MailBulkDone, MailBulkInput,
    MailIgnoredBy, MailReason, MailSkip, MailState,
};

/// The most messages one bulk action names.
const MOST_BULK: usize = 5_000;

impl State {
    /// Makes the transaction a waiting message is about.
    pub fn create_from_mail(&mut self, id: &str) -> Outcome {
        let row = self.mail.message(id).ok_or(BackendError::NotFound)?;
        if !row.message.state.is_waiting() {
            return Err(BackendError::Conflict(
                "Only a waiting message can be made into a transaction".to_owned(),
            ));
        }
        self.make_from_mail(id).map(drop)
    }

    /// Deletes the transaction made from a message; the message waits again, as undone.
    pub fn undo_mail(&mut self, id: &str) -> Outcome {
        let row = self.mail.message(id).ok_or(BackendError::NotFound)?;
        let made = row.message.transaction_id.clone();
        let made = made.filter(|_| self.is_undoable(row));
        let nothing = "Nothing made from this message can be taken back";
        let made = made.ok_or_else(|| BackendError::Conflict(nothing.to_owned()))?;
        self.delete_transaction(&made)?;
        self.mail.set_details(&made, "", String::new());
        if let Some(row) = self.mail.message_mut(id) {
            row.message.state = MailState::Attention;
            row.message.reason = Some(MailReason::Undone);
            row.message.transaction_id = None;
        }
        Ok(())
    }

    pub fn delete_mail(&mut self, id: &str) -> Outcome {
        let before = self.mail.messages.len();
        self.mail.messages.retain(|row| row.message.id != id);
        if self.mail.messages.len() == before {
            return Err(BackendError::NotFound);
        }
        Ok(())
    }

    /// Why one message is left out of a bulk action, or nothing when it applies.
    fn mail_bulk_refusal(row: Option<&MailRow>, action: MailBulkAction) -> Option<&'static str> {
        let Some(row) = row else {
            return Some("No such message");
        };
        let state = row.message.state;
        let by_person = row.message.ignored_by == Some(MailIgnoredBy::Person);
        match action {
            MailBulkAction::Ignore if !state.is_waiting() => {
                Some("Only a message that waits can be set aside")
            }
            MailBulkAction::Restore if !by_person => {
                Some("Only a message a person set aside comes back")
            }
            MailBulkAction::Reprocess if !(state.is_waiting() || state == MailState::Ignored) => {
                Some("A matched or made message is not read again")
            }
            _ => None,
        }
    }

    pub fn bulk_mail(&mut self, input: MailBulkInput, is_model_on: bool) -> Outcome<MailBulkDone> {
        if input.ids.is_empty() || input.ids.len() > MOST_BULK {
            return Err(BackendError::invalid("Name 1 to 5000 messages"));
        }
        let mut done = MailBulkDone::default();
        for id in &input.ids {
            if let Some(reason) = Self::mail_bulk_refusal(self.mail.message(id), input.action) {
                let skip = MailSkip {
                    id: id.clone(),
                    reason: reason.to_owned(),
                };
                done.skipped.push(skip);
                continue;
            }
            match input.action {
                MailBulkAction::Ignore => self.set_aside(id),
                MailBulkAction::Restore => self.bring_back(id),
                MailBulkAction::Reprocess => self.read_mail(id, is_model_on),
                MailBulkAction::Delete => self.delete_mail(id)?,
            }
            done.changed += 1;
        }
        Ok(done)
    }

    /// The reason stays, so a restore knows whether the message waited or was pending.
    fn set_aside(&mut self, id: &str) {
        if let Some(row) = self.mail.message_mut(id) {
            row.message.state = MailState::Ignored;
            row.message.ignored_by = Some(MailIgnoredBy::Person);
        }
    }

    fn bring_back(&mut self, id: &str) {
        if let Some(row) = self.mail.message_mut(id) {
            let is_waiting = row.message.reason.is_some();
            row.message.state = if is_waiting {
                MailState::Attention
            } else {
                MailState::Pending
            };
            row.message.ignored_by = None;
        }
    }

    pub fn set_mail_account(&mut self, account_id: Option<Id>) -> Outcome {
        let account_id = account_id.filter(|id| !id.is_empty());
        if let Some(account) = &account_id {
            self.ensure_account(account)?;
        }
        self.mail.account_id = account_id;
        Ok(())
    }

    pub fn set_transaction_details(&mut self, id: &str, text: &str) -> Outcome {
        if !self.transactions.iter().any(|row| row.id == id) {
            return Err(BackendError::NotFound);
        }
        let is_bad = |c: char| c.is_control() && !matches!(c, '\n' | '\t' | '\r');
        if text.chars().count() > MAX_DETAILS_CHARS || text.chars().any(is_bad) {
            return Err(BackendError::invalid(
                "Details are at most 20,000 characters without control characters",
            ));
        }
        self.mail.set_details(id, text, stamp(clock().now));
        Ok(())
    }
}
