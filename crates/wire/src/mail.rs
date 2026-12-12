use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// What became of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailState {
    /// Stored, and not finished: the model was out of reach on the last run.
    Pending,
    Matched,
    Created,
    Attention,
    Ignored,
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

/// Who set a message aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailIgnoredBy {
    Rule,
    Person,
    /// The sender allowlist or the receiving server's verdicts; nothing of it was kept.
    Refused,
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

/// One received message as a list shows it. Text fields are the sender's, cleaned and capped:
/// shown as text, never as markup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMessageData {
    pub id: String,
    /// RFC 3339.
    pub received_at: String,
    /// The original sender: a forward's, else the From address.
    pub sender: Option<String>,
    pub sender_name: Option<String>,
    /// The inbox it came through: the outer From of a forward.
    pub forwarder: Option<String>,
    /// The address it was sent to.
    pub recipient: Option<String>,
    pub subject: String,
    pub state: MailState,
    pub reason: Option<MailReason>,
    pub ignored_by: Option<MailIgnoredBy>,
    pub merchant: Option<String>,
    /// Signed minor units: a purchase is negative.
    pub amount: Option<i64>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    pub order_number: Option<String>,
    pub merchant_by: Option<MailSource>,
    pub amount_by: Option<MailSource>,
    pub date_by: Option<MailSource>,
    /// What a rule or a person chose for the transaction.
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub account_id: Option<String>,
    pub transaction_id: Option<String>,
    pub proposal_id: Option<String>,
    pub rule_id: Option<String>,
    pub attachments: u32,
}

impl ResponsableData for MailMessageData {}

/// One line of what was bought, as read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailLineData {
    pub text: String,
    /// Positive minor units; a discount is negative.
    pub amount: i64,
}

/// A file that came with a message. Its bytes are kept only for a PDF or an image within
/// the size limit, and only until the text is removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAttachmentData {
    pub index: u32,
    pub name: String,
    pub content_type: String,
    pub size: u64,
    pub is_kept: bool,
}

/// A transaction a message may be about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailCandidateData {
    pub transaction_id: String,
    pub date: String,
    pub amount: i64,
    pub payee: Option<String>,
    pub account: Option<String>,
}

/// One message in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailDetailData {
    pub message: MailMessageData,
    /// The body as text; `None` once the retention removed it.
    pub text: Option<String>,
    pub lines: Vec<MailLineData>,
    pub attachments: Vec<MailAttachmentData>,
    /// For `several_matches`: the transactions it could be, best first.
    pub candidates: Vec<MailCandidateData>,
    /// The transaction it is tied to, while the budget has it.
    #[serde(default)]
    pub transaction: Option<MailCandidateData>,
    pub rule_name: Option<String>,
    /// A transaction made from it that can still be taken back.
    pub is_undoable: bool,
}

impl ResponsableData for MailDetailData {}

/// The counts of a budget's mail. All zero, and `enabled` false, while the feature is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSummaryData {
    pub enabled: bool,
    #[serde(default)]
    pub receives_forwarded_mail: bool,
    /// The address mail is forwarded to, as configured.
    pub address: Option<String>,
    /// The account a transaction made from mail goes in, unless a rule names one.
    pub account_id: Option<String>,
    pub is_model_on: bool,
    #[serde(default)]
    pub analysis: MailAnalysisData,
    pub pending: u32,
    pub matched: u32,
    pub created: u32,
    pub attention: u32,
    pub ignored: u32,
    pub rules: u32,
}

impl ResponsableData for MailSummaryData {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAnalysisData {
    pub model: Option<String>,
    pub thinking: bool,
    pub categorization_enabled: bool,
    pub auto_apply: bool,
    pub auto_confidence: u8,
    pub max_tokens: u32,
    pub max_input_chars: usize,
    pub reply_retries: u32,
    pub max_retries: u32,
}

/// A skipped id of a bulk action, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSkipData {
    pub id: String,
    pub reason: String,
}

/// How a bulk action went.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailBulkResultData {
    pub changed: u32,
    pub skipped: Vec<MailSkipData>,
}

impl ResponsableData for MailBulkResultData {}

/// A transaction's long text, kept on the server beside the budget.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionDetailsData {
    pub transaction_id: String,
    pub text: String,
    /// RFC 3339; `None` while there is no text.
    pub updated_at: Option<String>,
    /// The received message it is tied to, when it is.
    pub mail_id: Option<String>,
}

impl ResponsableData for TransactionDetailsData {}
