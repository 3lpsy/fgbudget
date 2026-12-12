use serde::{Deserialize, Serialize};

use super::Id;

/// What a mail rule's condition looks at, and how. Every comparison ignores case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailConditionKind {
    SenderIs,
    /// The sender's domain is this one or under it.
    SenderEndsWith,
    ForwarderIs,
    RecipientIs,
    /// Every word of the value is in the subject.
    SubjectContains,
    /// A regular expression over the subject, at most 200 characters.
    SubjectMatches,
}

impl MailConditionKind {
    pub const ALL: [Self; 6] = [
        Self::SenderIs,
        Self::SenderEndsWith,
        Self::ForwarderIs,
        Self::RecipientIs,
        Self::SubjectContains,
        Self::SubjectMatches,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SenderIs => "sender_is",
            Self::SenderEndsWith => "sender_ends_with",
            Self::ForwarderIs => "forwarder_is",
            Self::RecipientIs => "recipient_is",
            Self::SubjectContains => "subject_contains",
            Self::SubjectMatches => "subject_matches",
        }
    }

    /// The picker's words.
    pub fn label(self) -> &'static str {
        match self {
            Self::SenderIs => "Sender is",
            Self::SenderEndsWith => "Sender's domain is",
            Self::ForwarderIs => "Forwarded by",
            Self::RecipientIs => "Sent to",
            Self::SubjectContains => "Subject contains",
            Self::SubjectMatches => "Subject matches",
        }
    }

    /// How a rule's sentence says it, before the value.
    pub fn phrase(self) -> &'static str {
        match self {
            Self::SenderIs => "the sender is",
            Self::SenderEndsWith => "the sender's domain is",
            Self::ForwarderIs => "it was forwarded by",
            Self::RecipientIs => "it was sent to",
            Self::SubjectContains => "the subject contains",
            Self::SubjectMatches => "the subject matches",
        }
    }

    pub fn named(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailCondition {
    pub kind: MailConditionKind,
    pub value: String,
}

/// Which readers a message the rule takes is read by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailReader {
    /// Patterns, then the model for what they missed.
    #[default]
    Auto,
    Patterns,
    Model,
}

impl MailReader {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Patterns, Self::Model];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Patterns => "patterns",
            Self::Model => "model",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Patterns, then the model",
            Self::Patterns => "Patterns only",
            Self::Model => "The model",
        }
    }

    pub fn named(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|reader| reader.as_str() == value)
            .unwrap_or_default()
    }
}

/// What a rule does. `ignore` sets the message aside and the rest is unused.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailActions {
    #[serde(default)]
    pub ignore: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Id>,
    #[serde(default)]
    pub reader: MailReader,
}

/// A mail rule. The first rule, by position, whose conditions all hold takes a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRule {
    pub id: Id,
    pub name: String,
    /// From 0.
    pub position: u32,
    pub conditions: Vec<MailCondition>,
    pub actions: MailActions,
    pub created_at: String,
    pub updated_at: String,
}

/// A new rule, last unless `position` says where.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRuleInput {
    pub name: String,
    pub conditions: Vec<MailCondition>,
    pub actions: MailActions,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
}

/// What is given replaces what the rule had.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRulePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Vec<MailCondition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<MailActions>,
}

/// A rule as drafted, against one stored message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRuleTest {
    pub conditions: Vec<MailCondition>,
    pub message_id: Id,
}

/// Whether the drafted rule takes the message, and which conditions hold, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRuleTestResult {
    pub is_match: bool,
    pub conditions: Vec<bool>,
}

/// The most conditions one rule holds, and the most rules a budget holds.
pub const MAX_MAIL_CONDITIONS: usize = 10;
pub const MAX_MAIL_RULES: usize = 200;
