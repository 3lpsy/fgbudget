use serde::{Deserialize, Serialize};

use super::{Id, MailState};

/// The counts of a budget's mail. All zero, and `enabled` false, while the feature is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSummary {
    pub enabled: bool,
    #[serde(default)]
    pub receives_forwarded_mail: bool,
    /// The address mail is forwarded to.
    pub address: Option<String>,
    /// The account a transaction made from mail goes in, unless a rule names one.
    pub account_id: Option<Id>,
    pub is_model_on: bool,
    #[serde(default)]
    pub analysis: MailAnalysis,
    pub pending: u32,
    pub matched: u32,
    pub created: u32,
    pub attention: u32,
    pub ignored: u32,
    pub rules: u32,
}

impl MailSummary {
    /// How many messages are in `state`.
    pub fn count(&self, state: MailState) -> u32 {
        match state {
            MailState::Pending => self.pending,
            MailState::Matched => self.matched,
            MailState::Created => self.created,
            MailState::Attention => self.attention,
            MailState::Ignored => self.ignored,
        }
    }

    pub fn total(&self) -> u32 {
        MailState::ALL
            .into_iter()
            .map(|state| self.count(state))
            .fold(0, u32::saturating_add)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAnalysis {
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
