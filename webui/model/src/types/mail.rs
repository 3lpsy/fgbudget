use serde::{Deserialize, Serialize};

use super::Id;
use crate::Date;

/// What became of a received message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailState {
    /// Stored, and not finished: the model was out of reach on the last run.
    Pending,
    Matched,
    Created,
    /// Waiting for a person, with a reason.
    Attention,
    Ignored,
}

impl MailState {
    pub const ALL: [Self; 5] = [
        Self::Attention,
        Self::Pending,
        Self::Matched,
        Self::Created,
        Self::Ignored,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Matched => "matched",
            Self::Created => "created",
            Self::Attention => "attention",
            Self::Ignored => "ignored",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Matched => "Matched",
            Self::Created => "Created",
            Self::Attention => "Needs attention",
            Self::Ignored => "Ignored",
        }
    }

    /// Whether a person may still decide what it becomes: set it aside, or make or assign it.
    pub fn is_waiting(self) -> bool {
        matches!(self, Self::Attention | Self::Pending)
    }
}

/// Why a message waits for a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailReason {
    NoMatch,
    NoAmount,
    NoAccount,
    SeveralMatches,
    ModelFailed,
    /// The transaction made from it was taken back.
    Undone,
    /// A person said the transaction it was matched to is not its own.
    NotAMatch,
}

impl MailReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::NoAmount => "No amount found",
            Self::NoAccount => "No account to put it in",
            Self::NoMatch => "No matching transaction",
            Self::SeveralMatches => "Several transactions match",
            Self::ModelFailed => "The model could not read it",
            Self::Undone => "Its transaction was undone",
            Self::NotAMatch => "Its match was set aside",
        }
    }
}

/// Who set a message aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailIgnoredBy {
    Rule,
    Person,
    /// The sender allowlist or the receiving server's checks; nothing of it was kept.
    Refused,
}

impl MailIgnoredBy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rule => "Ignored by a rule",
            Self::Person => "Ignored by a person",
            Self::Refused => "Refused at arrival",
        }
    }
}

/// Which reader found a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailSource {
    Rule,
    Pattern,
    Model,
    Person,
}

impl MailSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rule => "Rule",
            Self::Pattern => "Pattern",
            Self::Model => "Model",
            Self::Person => "Person",
        }
    }
}

/// One received message as a list shows it. Its texts are the sender's: shown as text,
/// never as markup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMessage {
    pub id: Id,
    /// RFC 3339.
    pub received_at: String,
    /// The original sender: a forward's, else the From address.
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    /// The inbox it came through: the outer From of a forward.
    pub forwarder: Option<String>,
    pub recipient: Option<String>,
    pub subject: String,
    pub state: MailState,
    pub reason: Option<MailReason>,
    pub ignored_by: Option<MailIgnoredBy>,
    pub merchant: Option<String>,
    /// Signed minor units: a purchase is negative.
    pub amount: Option<i64>,
    pub date: Option<Date>,
    pub order_number: Option<String>,
    pub merchant_by: Option<MailSource>,
    pub amount_by: Option<MailSource>,
    pub date_by: Option<MailSource>,
    /// What a rule or a person chose for the transaction.
    pub payee_id: Option<Id>,
    pub category_id: Option<Id>,
    pub account_id: Option<Id>,
    pub transaction_id: Option<Id>,
    pub proposal_id: Option<Id>,
    pub rule_id: Option<Id>,
    pub attachments: u32,
}

impl MailMessage {
    /// Who it is from as a person reads it: the sender's name, else the address.
    pub fn from_words(&self) -> String {
        self.sender_name
            .clone()
            .or_else(|| self.sender.clone())
            .unwrap_or_else(|| "Unknown sender".to_owned())
    }
}

/// One line of what was bought, as read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailLine {
    pub text: String,
    /// Positive minor units; a discount is negative.
    pub amount: i64,
}

/// A file that came with a message. Its bytes are kept only for a PDF or an image within the
/// size limit, and only until the text is removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAttachment {
    pub index: u32,
    pub name: String,
    pub content_type: String,
    pub size: u64,
    pub is_kept: bool,
}

/// A transaction a message may be about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailCandidate {
    pub transaction_id: Id,
    pub date: Date,
    pub amount: i64,
    pub payee: Option<String>,
    pub account: Option<String>,
}

/// One message in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailDetail {
    pub message: MailMessage,
    /// The body as text; `None` once the retention removed it.
    pub text: Option<String>,
    pub lines: Vec<MailLine>,
    pub attachments: Vec<MailAttachment>,
    /// For `several_matches`: the transactions it could be, best first.
    pub candidates: Vec<MailCandidate>,
    /// The transaction it was matched to or made from, while it is there.
    #[serde(default)]
    pub transaction: Option<MailCandidate>,
    pub rule_name: Option<String>,
    /// A transaction made from it that can still be taken back.
    pub is_undoable: bool,
}
