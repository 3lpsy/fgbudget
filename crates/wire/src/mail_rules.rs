use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::checks::done;
use crate::validate::{invalid, validate_id, validate_name};

const MAX_VALUE_CHARS: usize = 200;
const MAX_CONDITIONS: usize = 10;

/// What a condition looks at, and how. Every comparison ignores case.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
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

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailConditionData {
    pub kind: MailConditionKind,
    pub value: String,
}

/// Which readers a message the rule takes is read by.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MailReader {
    /// Patterns, then the model for what they missed.
    #[default]
    Auto,
    Patterns,
    Model,
}

/// What a rule does. `ignore` sets the message aside and the rest is unused.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailActionsData {
    #[serde(default)]
    pub ignore: bool,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
    #[serde(default)]
    pub reader: MailReader,
}

/// A mail rule. The first rule, by position, whose conditions all hold takes a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRuleData {
    pub id: String,
    pub name: String,
    /// From 0.
    pub position: u32,
    pub conditions: Vec<MailConditionData>,
    pub actions: MailActionsData,
    pub created_at: String,
    pub updated_at: String,
}

impl ResponsableData for MailRuleData {}

fn check_conditions(errors: &mut ValidationErrors, conditions: &[MailConditionData]) {
    if conditions.is_empty() || conditions.len() > MAX_CONDITIONS {
        errors.add("conditions", invalid("A rule has 1 to 10 conditions"));
    }
    let is_bad = |condition: &MailConditionData| {
        let value = condition.value.trim();
        value.is_empty()
            || value.chars().count() > MAX_VALUE_CHARS
            || value.chars().any(char::is_control)
    };
    if conditions.iter().any(is_bad) {
        errors.add(
            "conditions",
            invalid("A condition's value is 1 to 200 characters without control characters"),
        );
    }
}

fn check_actions(errors: &mut ValidationErrors, actions: &MailActionsData) {
    for (field, id) in [
        ("payee_id", &actions.payee_id),
        ("category_id", &actions.category_id),
        ("account_id", &actions.account_id),
    ] {
        if let Some(Err(error)) = id.as_deref().map(validate_id) {
            errors.add(field, error);
        }
    }
}

/// `POST /mail/rules`: a new rule, last unless `position` says where.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailRuleStoreData {
    pub name: String,
    pub conditions: Vec<MailConditionData>,
    #[serde(default)]
    pub actions: MailActionsData,
    #[serde(default)]
    pub position: Option<u32>,
}

impl Validate for MailRuleStoreData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if let Err(error) = validate_name(&self.name) {
            errors.add("name", error);
        }
        check_conditions(&mut errors, &self.conditions);
        check_actions(&mut errors, &self.actions);
        done(errors)
    }
}

/// `PATCH /mail/rules/{id}`: what is given replaces what the rule had.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailRuleUpdateData {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub conditions: Option<Vec<MailConditionData>>,
    #[serde(default)]
    pub actions: Option<MailActionsData>,
}

impl Validate for MailRuleUpdateData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if let Some(Err(error)) = self.name.as_deref().map(validate_name) {
            errors.add("name", error);
        }
        if let Some(conditions) = &self.conditions {
            check_conditions(&mut errors, conditions);
        }
        if let Some(actions) = &self.actions {
            check_actions(&mut errors, actions);
        }
        done(errors)
    }
}

/// `POST /mail/rules/{id}/move`: the rule's new place, from 0; past the end is last.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct MailRuleMoveData {
    pub position: u32,
}

/// `POST /mail/rules/test`: a rule as drafted, against one stored message.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailRuleTestData {
    pub conditions: Vec<MailConditionData>,
    pub message_id: String,
}

impl Validate for MailRuleTestData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        check_conditions(&mut errors, &self.conditions);
        if let Err(error) = validate_id(&self.message_id) {
            errors.add("message_id", error);
        }
        done(errors)
    }
}

/// Whether the drafted rule takes the message, and which conditions hold, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRuleTestResultData {
    pub is_match: bool,
    pub conditions: Vec<bool>,
}

impl ResponsableData for MailRuleTestResultData {}
