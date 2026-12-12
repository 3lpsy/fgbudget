//! A person's writes to received mail, each refused as the server refuses it.
use crate::mail_rows::{MailRow, stamp};
use crate::mail_text::made_details;
use crate::seed::clock;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Date, Id, MailMessage, MailPatch, MailReason, MailSource, MailState,
    MailStoreInput,
};

const MOST_SUBJECT: usize = 300;
const MOST_TEXT: usize = 100_000;
const MOST_MERCHANT: usize = 255;
const MOST_ORDER: usize = 64;
const MOST_AMOUNT: i64 = 100_000_000_000;

fn is_with_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

fn ensure_line(text: Option<&str>, most: usize, what: &str) -> Outcome {
    match text {
        Some(text) if text.chars().count() > most || is_with_control(text) => {
            Err(BackendError::invalid(format!(
                "The {what} is too long or holds control characters"
            )))
        }
        _ => Ok(()),
    }
}

/// An empty id clears; any other must name one of the budget's.
fn chosen(id: Option<&str>) -> Option<Option<Id>> {
    id.map(|id| Some(id.to_owned()).filter(|id| !id.is_empty()))
}

impl State {
    /// A pasted message, stored as arrived mail is and read at once.
    pub fn paste_mail(&mut self, input: MailStoreInput, is_model_on: bool) -> Outcome<Id> {
        let subject = input.subject.trim();
        ensure_line(Some(subject), MOST_SUBJECT, "subject")?;
        let is_address = |address: &str| {
            address.contains('@') && !address.chars().any(|c| c.is_whitespace() || c.is_control())
        };
        let sender = input
            .sender
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if sender.is_some_and(|sender| !is_address(sender)) {
            return Err(BackendError::invalid("A sender is one email address"));
        }
        let text = input.text.trim();
        if text.is_empty() {
            return Err(BackendError::invalid("Paste the message's text"));
        }
        let is_bad = |c: char| c.is_control() && !matches!(c, '\n' | '\t' | '\r');
        if text.chars().count() > MOST_TEXT || text.chars().any(is_bad) {
            return Err(BackendError::invalid(
                "The text is too long or holds control characters",
            ));
        }
        let id = self.new_id("mail");
        let message = MailMessage {
            id: id.clone(),
            received_at: stamp(clock().now),
            sender: sender.map(str::to_lowercase),
            sender_name: None,
            forwarder: None,
            recipient: None,
            subject: subject.to_owned(),
            state: MailState::Pending,
            reason: None,
            ignored_by: None,
            merchant: None,
            amount: None,
            date: None,
            order_number: None,
            merchant_by: None,
            amount_by: None,
            date_by: None,
            payee_id: None,
            category_id: None,
            account_id: None,
            transaction_id: None,
            proposal_id: None,
            rule_id: None,
            attachments: 0,
        };
        self.mail.messages.push(MailRow {
            message,
            text: Some(text.to_owned()),
            lines: Vec::new(),
            attachments: Vec::new(),
            candidates: Vec::new(),
        });
        self.read_mail(&id, is_model_on);
        Ok(id)
    }

    fn ensure_choice(
        &self,
        payee: Option<&str>,
        category: Option<&str>,
        account: Option<&str>,
    ) -> Outcome {
        if let Some(Some(payee)) = chosen(payee)
            && self.payee_name(&payee).is_none()
        {
            return Err(BackendError::invalid("No such payee"));
        }
        if let Some(Some(category)) = chosen(category) {
            self.ensure_category(&category)?;
        }
        if let Some(Some(account)) = chosen(account) {
            self.ensure_account(&account)?;
        }
        Ok(())
    }

    /// A person's corrections: what is given wins over what was read, and says so.
    pub fn update_mail(&mut self, id: &str, patch: MailPatch) -> Outcome {
        ensure_line(patch.merchant.as_deref(), MOST_MERCHANT, "merchant")?;
        ensure_line(patch.order_number.as_deref(), MOST_ORDER, "order number")?;
        if patch
            .amount
            .is_some_and(|amount| amount == 0 || amount.abs() > MOST_AMOUNT)
        {
            return Err(BackendError::invalid(
                "An amount is not zero and within range",
            ));
        }
        let date = match patch.date.as_deref() {
            Some("") => Some(None),
            Some(day) => {
                Some(Some(day.parse::<Date>().map_err(|_| {
                    BackendError::invalid("A day is written YYYY-MM-DD")
                })?))
            }
            None => None,
        };
        self.ensure_choice(
            patch.payee_id.as_deref(),
            patch.category_id.as_deref(),
            patch.account_id.as_deref(),
        )?;
        // A message given the amount or the account it waited for is decided again.
        let gives = (patch.amount.is_some(), chosen(patch.account_id.as_deref()));
        let row = self.mail.message_mut(id).ok_or(BackendError::NotFound)?;
        let message = &mut row.message;
        if let Some(merchant) = patch.merchant {
            let merchant = merchant.trim().to_owned();
            message.merchant_by = (!merchant.is_empty()).then_some(MailSource::Person);
            message.merchant = Some(merchant).filter(|text| !text.is_empty());
        }
        if let Some(amount) = patch.amount {
            message.amount = Some(amount);
            message.amount_by = Some(MailSource::Person);
        }
        if let Some(date) = date {
            message.date = date;
            message.date_by = date.map(|_| MailSource::Person);
        }
        if let Some(order) = patch.order_number {
            message.order_number = Some(order.trim().to_owned()).filter(|text| !text.is_empty());
        }
        for (held, given) in [
            (&mut message.payee_id, patch.payee_id),
            (&mut message.category_id, patch.category_id),
            (&mut message.account_id, patch.account_id),
        ] {
            if let Some(given) = chosen(given.as_deref()) {
                *held = given;
            }
        }
        let is_answered = message.state == MailState::Attention
            && match message.reason {
                Some(MailReason::NoAmount | MailReason::ModelFailed) => gives.0,
                Some(MailReason::NoAccount) => matches!(gives.1, Some(Some(_))),
                _ => false,
            };
        if is_answered {
            let message = message.clone();
            let settled = self.settle(id, &message);
            self.decide_mail(id, message, settled);
        }
        Ok(())
    }

    /// Ties a message to a transaction the budget has and no other message is tied to. A
    /// matched message may move to another; one a transaction was made from is undone first.
    pub fn assign_mail(&mut self, id: &str, transaction_id: &str) -> Outcome {
        let row = self.mail.message(id).ok_or(BackendError::NotFound)?;
        if row.message.state == MailState::Created {
            return Err(BackendError::Conflict(
                "A transaction was made from this message; undo it first".to_owned(),
            ));
        }
        if self.mail.tied_to(transaction_id, id).is_some() {
            return Err(BackendError::Conflict(
                "Another message is tied to that transaction".to_owned(),
            ));
        }
        if !self.transactions.iter().any(|row| row.id == transaction_id) {
            return Err(BackendError::NotFound);
        }
        let row = self.mail.message_mut(id).ok_or(BackendError::NotFound)?;
        row.message.state = MailState::Matched;
        row.message.transaction_id = Some(transaction_id.to_owned());
        row.message.reason = None;
        row.message.ignored_by = None;
        row.candidates.clear();
        self.note_match(id);
        Ok(())
    }

    /// A matched transaction takes the message's details only while it has none.
    pub fn note_match(&mut self, id: &str) {
        let Some(row) = self.mail.message(id) else {
            return;
        };
        let Some(transaction) = row.message.transaction_id.clone() else {
            return;
        };
        if self.mail.details_of(&transaction).is_some() {
            return;
        }
        let details = made_details(&row.message, row.text.as_deref());
        self.mail
            .set_details(&transaction, &details, stamp(clock().now));
    }
}
