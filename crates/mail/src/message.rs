use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_mail_read::{Found, Line, Reading, Source};
use fgbudget_orm::mail_message;
use serde::{Deserialize, Serialize};

use crate::{IgnoredBy, MailError, Reason, State};

/// What a rule or a person chose for the transaction a message is about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub account_id: Option<String>,
}

/// One stored message, its stored text parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub file_id: String,
    pub object_key: Option<String>,
    pub received_at: DateTime<Utc>,
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    pub forwarder: Option<String>,
    pub recipient: Option<String>,
    pub subject: String,
    pub state: State,
    pub reason: Option<Reason>,
    pub ignored_by: Option<IgnoredBy>,
    pub reading: Reading,
    pub choice: Choice,
    /// A person chose the payee, category and account; no rule replaces them.
    pub is_choice_personal: bool,
    pub rule_id: Option<String>,
    pub transaction_id: Option<String>,
    pub proposal_id: Option<String>,
    pub pending_proposal: bool,
    pub pending_receipt: bool,
    pub candidates: Vec<String>,
    pub attempts: u32,
    pub attachment_count: u32,
    pub updated_at: DateTime<Utc>,
}

/// A line as `lines` keeps it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredLine {
    pub text: String,
    pub amount: i64,
}

pub(crate) fn lines_json(lines: &[Line]) -> Result<Option<String>, MailError> {
    if lines.is_empty() {
        return Ok(None);
    }
    let stored: Vec<StoredLine> = lines
        .iter()
        .map(|line| StoredLine {
            text: line.text.clone(),
            amount: line.amount,
        })
        .collect();
    serde_json::to_string(&stored)
        .map(Some)
        .map_err(|_| MailError::Stored("lines"))
}

fn found<T>(value: Option<T>, by: Option<&str>) -> Option<Found<T>> {
    let by = by.and_then(Source::parse).unwrap_or(Source::Pattern);
    value.map(|value| Found::new(value, by))
}

fn parsed<T>(
    value: Option<&str>,
    parse: fn(&str) -> Option<T>,
    what: &'static str,
) -> Result<Option<T>, MailError> {
    value
        .map(|value| parse(value).ok_or(MailError::Stored(what)))
        .transpose()
}

impl Message {
    pub(crate) fn from_row(row: mail_message::Model) -> Result<Self, MailError> {
        let state = State::parse(&row.state).ok_or(MailError::Stored("state"))?;
        let reason = parsed(row.reason.as_deref(), Reason::parse, "reason")?;
        let ignored_by = parsed(row.ignored_by.as_deref(), IgnoredBy::parse, "ignored_by")?;
        let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
        let date = parsed(row.date.as_deref(), day, "date")?;
        let lines: Vec<StoredLine> = match row.lines.as_deref() {
            Some(text) => serde_json::from_str(text).map_err(|_| MailError::Stored("lines"))?,
            None => Vec::new(),
        };
        let candidates: Vec<String> = match row.candidates.as_deref() {
            Some(text) => {
                serde_json::from_str(text).map_err(|_| MailError::Stored("candidates"))?
            }
            None => Vec::new(),
        };
        Ok(Self {
            reading: Reading {
                merchant: found(row.merchant, row.merchant_by.as_deref()),
                amount: found(row.amount, row.amount_by.as_deref()),
                date: found(date, row.date_by.as_deref()),
                order_number: found(row.order_number, Some(Source::Pattern.as_str())),
                lines: lines
                    .into_iter()
                    .map(|line| Line {
                        text: line.text,
                        amount: line.amount,
                    })
                    .collect(),
                extra: row.extra,
            },
            choice: Choice {
                payee_id: row.payee_id,
                category_id: row.category_id,
                account_id: row.account_id,
            },
            is_choice_personal: row.chosen_by.as_deref() == Some("person"),
            id: row.id,
            file_id: row.file_id,
            object_key: row.object_key,
            received_at: row.received_at,
            sender: row.sender,
            sender_name: row.sender_name,
            forwarder: row.forwarder,
            recipient: row.recipient,
            subject: row.subject,
            state,
            reason,
            ignored_by,
            rule_id: row.rule_id,
            transaction_id: row.transaction_id,
            proposal_id: row.proposal_id,
            pending_proposal: row.pending_proposal,
            pending_receipt: row.pending_receipt,
            candidates,
            attempts: u32::try_from(row.attempts).unwrap_or_default(),
            attachment_count: u32::try_from(row.attachment_count).unwrap_or_default(),
            updated_at: row.updated_at,
        })
    }
}
