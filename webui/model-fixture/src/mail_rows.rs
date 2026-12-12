//! What the pretend server keeps of received mail: each message with its text, lines and
//! attachments, the rules in their order, the mail account and transactions' details.
use fgbudget_webui_model::{
    Date, Id, MailActions, MailAttachment, MailCondition, MailLine, MailMessage, MailState,
};

/// One received message and what the server keeps beside it.
pub(super) struct MailRow {
    pub message: MailMessage,
    /// The body as text; `None` for a refused message or once retention removed it.
    pub text: Option<String>,
    pub lines: Vec<MailLine>,
    pub attachments: Vec<MailAttachment>,
    /// For `several_matches`: the transactions it could be, best first.
    pub candidates: Vec<Id>,
}

/// One mail rule; its position is its place in `MailBook::rules`.
pub(super) struct MailRuleRow {
    pub id: Id,
    pub name: String,
    pub conditions: Vec<MailCondition>,
    pub actions: MailActions,
    pub created_at: String,
    pub updated_at: String,
}

/// A transaction's long text.
pub(super) struct DetailsRow {
    pub transaction_id: Id,
    pub text: String,
    pub updated_at: String,
}

/// Everything of one budget's received mail.
#[derive(Default)]
pub(super) struct MailBook {
    pub messages: Vec<MailRow>,
    pub rules: Vec<MailRuleRow>,
    /// Where a transaction made from mail goes, unless a rule or a person names an account.
    pub account_id: Option<Id>,
    pub details: Vec<DetailsRow>,
    pub address: Option<String>,
}

impl MailBook {
    pub fn message(&self, id: &str) -> Option<&MailRow> {
        self.messages.iter().find(|row| row.message.id == id)
    }

    pub fn message_mut(&mut self, id: &str) -> Option<&mut MailRow> {
        self.messages.iter_mut().find(|row| row.message.id == id)
    }

    /// The message a transaction is tied to, other than `except`.
    pub fn tied_to(&self, transaction_id: &str, except: &str) -> Option<&MailRow> {
        self.messages.iter().find(|row| {
            row.message.id != except
                && row.message.transaction_id.as_deref() == Some(transaction_id)
                && matches!(row.message.state, MailState::Matched | MailState::Created)
        })
    }

    pub fn details_of(&self, transaction_id: &str) -> Option<&DetailsRow> {
        self.details
            .iter()
            .find(|row| row.transaction_id == transaction_id)
    }

    /// Writes a transaction's details; empty removes them.
    pub fn set_details(&mut self, transaction_id: &str, text: &str, at: String) {
        self.details
            .retain(|row| row.transaction_id != transaction_id);
        if !text.is_empty() {
            self.details.push(DetailsRow {
                transaction_id: transaction_id.to_owned(),
                text: text.to_owned(),
                updated_at: at,
            });
        }
    }
}

/// A Unix time as RFC 3339 in UTC, as the server writes times.
pub(super) fn stamp(unix: i64) -> String {
    let day = Date::from_days(unix.div_euclid(86_400));
    let seconds = unix.rem_euclid(86_400);
    let (hours, minutes, rest) = (seconds / 3_600, seconds % 3_600 / 60, seconds % 60);
    format!("{day}T{hours:02}:{minutes:02}:{rest:02}Z")
}

/// The day an RFC 3339 time falls on in UTC, when it reads as one.
pub(super) fn day_of(time: &str) -> Option<Date> {
    time.get(..10)?.parse().ok()
}
