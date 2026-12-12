//! Received mail as the API answers it: counts, a message in full, the list's order and a
//! transaction's tie to its message.
use crate::mail_rows::MailRow;
use crate::state::{Outcome, State};
use fgbudget_webui_model::{
    BackendError, Id, MailCandidate, MailDetail, MailMessage, MailQuery, MailRule, MailState,
    MailSummary, TransactionDetails,
};

const MOST_SEARCH: usize = 200;

impl State {
    pub fn mail_summary(&self, is_model_on: bool) -> MailSummary {
        let count = |state: MailState| {
            let found = self.mail.messages.iter();
            let found = found.filter(|row| row.message.state == state).count();
            u32::try_from(found).unwrap_or(u32::MAX)
        };
        MailSummary {
            enabled: true,
            receives_forwarded_mail: self.mail.address.is_some(),
            address: self.mail.address.clone(),
            account_id: self.mail.account_id.clone(),
            is_model_on,
            analysis: fgbudget_webui_model::MailAnalysis {
                model: is_model_on.then(|| "gemma-4-12b".to_owned()),
                categorization_enabled: is_model_on,
                auto_confidence: 90,
                max_tokens: 1024,
                max_input_chars: 8000,
                reply_retries: 2,
                max_retries: 1,
                ..Default::default()
            },
            pending: count(MailState::Pending),
            matched: count(MailState::Matched),
            created: count(MailState::Created),
            attention: count(MailState::Attention),
            ignored: count(MailState::Ignored),
            rules: u32::try_from(self.mail.rules.len()).unwrap_or(u32::MAX),
        }
    }

    /// Whether the transaction made from a message can still be taken back: it is there and
    /// no bank brought it in.
    pub fn is_undoable(&self, row: &MailRow) -> bool {
        let made = row.message.transaction_id.as_deref();
        row.message.state == MailState::Created
            && made.is_some_and(|id| {
                let is_there = self.transactions.iter().any(|tx| tx.id == id);
                is_there && !self.imported.contains(id)
            })
    }

    fn candidate(&self, transaction_id: &str) -> Option<MailCandidate> {
        let found = self.transaction_by_id(transaction_id)?;
        Some(MailCandidate {
            transaction_id: found.id,
            date: found.date,
            amount: found.amount,
            payee: Some(found.payee_name).filter(|name| !name.is_empty()),
            account: Some(found.account_name).filter(|name| !name.is_empty()),
        })
    }

    pub fn mail_detail(&self, id: &str) -> Outcome<MailDetail> {
        let row = self.mail.message(id).ok_or(BackendError::NotFound)?;
        let rule_name = row.message.rule_id.as_deref().and_then(|rule| {
            let found = self.mail.rules.iter().find(|held| held.id == rule);
            found.map(|held| held.name.clone())
        });
        Ok(MailDetail {
            message: row.message.clone(),
            text: row.text.clone(),
            lines: row.lines.clone(),
            attachments: row.attachments.clone(),
            candidates: row
                .candidates
                .iter()
                .filter_map(|id| self.candidate(id))
                .collect(),
            transaction: row
                .message
                .transaction_id
                .as_deref()
                .and_then(|id| self.candidate(id)),
            rule_name,
            is_undoable: self.is_undoable(row),
        })
    }

    /// The messages a page lists from, newest first, then by id.
    pub fn mail_listed(&self, query: &MailQuery) -> Outcome<Vec<MailMessage>> {
        if query.search.chars().count() > MOST_SEARCH {
            return Err(BackendError::invalid("A search is at most 200 characters"));
        }
        let wanted = query.search.trim().to_lowercase();
        let is_found = |message: &MailMessage| {
            let texts = [
                Some(&message.subject),
                message.sender.as_ref(),
                message.sender_name.as_ref(),
                message.merchant.as_ref(),
            ];
            wanted.is_empty()
                || texts
                    .into_iter()
                    .flatten()
                    .any(|text| text.to_lowercase().contains(&wanted))
        };
        let all = self.mail.messages.iter().map(|row| row.message.clone());
        let mut found: Vec<MailMessage> = all.collect();
        found.retain(|message| {
            query.state.is_none_or(|state| message.state == state) && is_found(message)
        });
        found.sort_by(|a, b| {
            b.received_at
                .cmp(&a.received_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(found)
    }

    pub fn mail_rules(&self) -> Vec<MailRule> {
        let rules = self.mail.rules.iter().enumerate();
        rules
            .map(|(place, row)| MailRule {
                id: row.id.clone(),
                name: row.name.clone(),
                position: u32::try_from(place).unwrap_or(u32::MAX),
                conditions: row.conditions.clone(),
                actions: row.actions.clone(),
                created_at: row.created_at.clone(),
                updated_at: row.updated_at.clone(),
            })
            .collect()
    }

    /// The message a transaction was matched to or made from.
    pub fn mail_link(&self, transaction_id: &str) -> Option<Id> {
        let tied = self.mail.tied_to(transaction_id, "");
        tied.map(|row| row.message.id.clone())
    }

    pub fn transaction_details(&self, id: &str) -> Outcome<TransactionDetails> {
        if !self.transactions.iter().any(|row| row.id == id) {
            return Err(BackendError::NotFound);
        }
        let kept = self.mail.details_of(id);
        Ok(TransactionDetails {
            transaction_id: id.to_owned(),
            text: kept.map(|row| row.text.clone()).unwrap_or_default(),
            updated_at: kept.map(|row| row.updated_at.clone()),
            mail_id: self.mail_link(id),
        })
    }
}
