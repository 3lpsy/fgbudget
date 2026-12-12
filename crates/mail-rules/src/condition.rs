use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::{Facts, RuleError};

const MAX_VALUE_CHARS: usize = 200;
// A pattern compiles to at most this much: enough for any subject rule, too little to matter.
const PATTERN_SIZE_LIMIT: usize = 256 * 1024;

/// What a condition looks at, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionKind {
    SenderIs,
    SenderEndsWith,
    ForwarderIs,
    RecipientIs,
    SubjectContains,
    SubjectMatches,
}

/// A condition as a rule keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCondition {
    pub kind: ConditionKind,
    pub value: String,
}

/// A condition ready to apply: values lower-cased, a pattern compiled.
#[derive(Debug, Clone)]
pub enum Condition {
    SenderIs(String),
    SenderEndsWith(String),
    ForwarderIs(String),
    RecipientIs(String),
    SubjectContains(Vec<String>),
    SubjectMatches(Regex),
}

impl Condition {
    pub fn compile(stored: &StoredCondition) -> Result<Self, RuleError> {
        let value = stored.value.trim();
        let is_value = !value.is_empty()
            && value.chars().count() <= MAX_VALUE_CHARS
            && !value.chars().any(char::is_control);
        if !is_value {
            return Err(RuleError::Value);
        }
        let lower = value.to_lowercase();
        Ok(match stored.kind {
            ConditionKind::SenderIs => Self::SenderIs(lower),
            ConditionKind::SenderEndsWith => {
                Self::SenderEndsWith(lower.trim_start_matches(['@', '.']).to_owned())
            }
            ConditionKind::ForwarderIs => Self::ForwarderIs(lower),
            ConditionKind::RecipientIs => Self::RecipientIs(lower),
            ConditionKind::SubjectContains => {
                Self::SubjectContains(lower.split_whitespace().map(str::to_owned).collect())
            }
            ConditionKind::SubjectMatches => Self::SubjectMatches(
                RegexBuilder::new(value)
                    .case_insensitive(true)
                    .size_limit(PATTERN_SIZE_LIMIT)
                    .dfa_size_limit(PATTERN_SIZE_LIMIT)
                    .build()
                    .map_err(|_| RuleError::Pattern)?,
            ),
        })
    }

    pub fn is_met(&self, facts: &Facts) -> bool {
        match self {
            Self::SenderIs(address) => facts.sender.as_deref() == Some(address.as_str()),
            Self::SenderEndsWith(domain) => facts.sender_domain().is_some_and(|found| {
                found == domain
                    || found
                        .strip_suffix(domain.as_str())
                        .is_some_and(|rest| rest.ends_with('.'))
            }),
            Self::ForwarderIs(address) => facts.forwarder.as_deref() == Some(address.as_str()),
            Self::RecipientIs(address) => facts.recipients.iter().any(|found| found == address),
            Self::SubjectContains(words) => words
                .iter()
                .all(|word| facts.subject.contains(word.as_str())),
            Self::SubjectMatches(pattern) => pattern.is_match(&facts.subject),
        }
    }
}
