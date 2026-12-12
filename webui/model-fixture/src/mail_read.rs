//! How the pretend server reads a message, in the pipeline's order: the first rule whose
//! conditions all hold, the patterns, a match among the budget's transactions, else a
//! transaction made from it. A value a person gave is never read over.
use crate::mail_conditions::is_met;
use crate::mail_rows::{day_of, stamp};
use crate::mail_text::{date_in, made_details, merchant_of, order_in, total_of};
use crate::seed::clock;
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{
    BackendError, Date, Id, MailActions, MailIgnoredBy, MailMessage, MailReader, MailReason,
    MailSource, MailState,
};

/// How far from a message's date a transaction it is about may be.
const MATCH_DAYS: i64 = 7;

/// What a read message becomes, the reason it waits and the transactions it may be about.
pub(super) type Settled = (MailState, Option<MailReason>, Vec<Id>);

fn conflict(why: &str) -> BackendError {
    BackendError::Conflict(why.to_owned())
}

impl State {
    /// The transactions a message of `amount` on `day` may be about, nearest first, none of
    /// them tied to another message.
    fn mail_candidates(&self, id: &str, amount: i64, day: Date) -> Vec<Id> {
        let apart = |tx: &TxRow| (tx.date.days() - day.days()).abs();
        let mut found: Vec<(i64, Id)> = self
            .transactions
            .iter()
            .filter(|tx| tx.amount == amount && tx.transfer_account_id.is_none())
            .filter(|tx| apart(tx) <= MATCH_DAYS && self.mail.tied_to(&tx.id, id).is_none())
            .map(|tx| (apart(tx), tx.id.clone()))
            .collect();
        found.sort();
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// Fills what the readers find into a message, keeping a person's values.
    fn fill(message: &mut MailMessage, text: &str, actions: &MailActions, by: MailSource) {
        let is_person = |source: Option<MailSource>| source == Some(MailSource::Person);
        if !is_person(message.merchant_by) {
            message.merchant = merchant_of(message);
            message.merchant_by = message.merchant.as_ref().map(|_| by);
        }
        if !is_person(message.amount_by) {
            message.amount = total_of(text);
            message.amount_by = message.amount.map(|_| by);
        }
        if !is_person(message.date_by) {
            message.date = date_in(text).or_else(|| day_of(&message.received_at));
            message.date_by = message.date.map(|_| by);
        }
        if message.order_number.is_none() {
            message.order_number = order_in(text);
        }
        let chosen = [
            (&mut message.payee_id, &actions.payee_id),
            (&mut message.category_id, &actions.category_id),
            (&mut message.account_id, &actions.account_id),
        ];
        for (held, from_rule) in chosen {
            if held.is_none() {
                held.clone_from(from_rule);
            }
        }
    }

    /// Reads one stored message from the start, as its arrival did, and settles what it
    /// becomes. Nothing happens to a message that is gone.
    pub fn read_mail(&mut self, id: &str, is_model_on: bool) {
        let Some(row) = self.mail.message(id) else {
            return;
        };
        let mut message = row.message.clone();
        let text = row.text.clone().unwrap_or_default();
        let rule = self.mail.rules.iter().find(|rule| {
            let mut conditions = rule.conditions.iter();
            conditions.all(|condition| is_met(condition, &message))
        });
        message.rule_id = rule.map(|rule| rule.id.clone());
        let actions = rule.map(|rule| rule.actions.clone()).unwrap_or_default();
        let (state, reason, candidates) = if actions.ignore {
            (MailState::Ignored, None, Vec::new())
        } else if actions.reader == MailReader::Model && !is_model_on {
            (MailState::Pending, None, Vec::new())
        } else {
            let by = match actions.reader {
                MailReader::Model => MailSource::Model,
                MailReader::Auto | MailReader::Patterns => MailSource::Pattern,
            };
            Self::fill(&mut message, &text, &actions, by);
            self.settle(id, &message)
        };
        message.ignored_by = actions.ignore.then_some(MailIgnoredBy::Rule);
        self.decide_mail(id, message, (state, reason, candidates));
    }

    /// Keeps what a message became: tied to its transaction, made into one, or waiting.
    pub(super) fn decide_mail(
        &mut self,
        id: &str,
        mut message: MailMessage,
        (state, reason, candidates): Settled,
    ) {
        let is_matched = state == MailState::Matched;
        message.state = state;
        message.reason = reason;
        message.transaction_id = candidates.first().filter(|_| is_matched).cloned();
        let is_made = state == MailState::Created;
        let waits = state == MailState::Attention;
        if let Some(row) = self.mail.message_mut(id) {
            row.message = message;
            row.candidates = if waits { candidates } else { Vec::new() };
        }
        if is_matched {
            self.note_match(id);
        }
        if is_made && self.make_from_mail(id).is_err() {
            // An account that is gone since the rule named it: the message waits instead.
            let has_amount = self
                .mail
                .message(id)
                .is_some_and(|row| row.message.amount.is_some());
            let reason = match has_amount {
                true => MailReason::NoAccount,
                false => MailReason::NoAmount,
            };
            if let Some(row) = self.mail.message_mut(id) {
                row.message.state = MailState::Attention;
                row.message.reason = Some(reason);
            }
        }
    }

    /// What a read message becomes: matched to the one transaction it is about, waiting with
    /// the candidates or the reason, or to be made.
    pub(super) fn settle(&self, id: &str, message: &MailMessage) -> Settled {
        let Some(amount) = message.amount else {
            return (MailState::Attention, Some(MailReason::NoAmount), Vec::new());
        };
        let day = message.date.unwrap_or(clock().today);
        let candidates = self.mail_candidates(id, amount, day);
        match candidates.len() {
            1 => (MailState::Matched, None, candidates),
            0 => (MailState::Attention, Some(MailReason::NoMatch), Vec::new()),
            _ => (
                MailState::Attention,
                Some(MailReason::SeveralMatches),
                candidates,
            ),
        }
    }

    /// Makes the transaction a message is about: the message's account or the mail account,
    /// its payee or one named after the merchant, its category, uncleared.
    pub fn make_from_mail(&mut self, id: &str) -> Outcome<Id> {
        let row = self.mail.message(id).ok_or(BackendError::NotFound)?;
        let (message, text) = (row.message.clone(), row.text.clone());
        let amount = message
            .amount
            .ok_or_else(|| conflict("Give the message an amount first"))?;
        let account = message
            .account_id
            .clone()
            .or_else(|| self.mail.account_id.clone());
        let account_id = account.ok_or_else(|| conflict("Choose an account for it first"))?;
        self.ensure_account(&account_id)?;
        let today = clock().today;
        let date = message.date.or_else(|| day_of(&message.received_at));
        let payee_id = match message.payee_id.clone() {
            Some(payee) => Some(payee),
            None => message
                .merchant
                .as_deref()
                .and_then(|name| self.payee_for(name)),
        };
        let made = self.new_id("tx");
        self.transactions.push(TxRow {
            id: made.clone(),
            date: date.unwrap_or(today),
            account_id,
            payee_id,
            category_id: message.category_id.clone(),
            amount,
            notes: String::new(),
            cleared: false,
            reconciled: false,
            pending: false,
            transfer_account_id: None,
            peer_id: None,
            splits: Vec::new(),
        });
        let details = made_details(&message, text.as_deref());
        self.mail.set_details(&made, &details, stamp(clock().now));
        if let Some(row) = self.mail.message_mut(id) {
            row.message.state = MailState::Created;
            row.message.transaction_id = Some(made.clone());
            row.message.reason = None;
            row.message.ignored_by = None;
            row.candidates.clear();
        }
        Ok(made)
    }
}
