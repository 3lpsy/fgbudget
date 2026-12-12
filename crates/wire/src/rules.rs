use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationError};

use crate::validate::validate_rule_value;

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleMatch {
    #[default]
    All,
    Any,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionField {
    ScheduledDate,
    Payee,
    ImportedPayee,
    Account,
    Amount,
    Notes,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOp {
    Is,
    IsNot,
    IsApprox,
    Contains,
    DoesNotContain,
    StartsWith,
    EndsWith,
    IsBetween,
    GreaterThan,
    LessThan,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionData {
    pub field: ConditionField,
    pub op: ConditionOp,
    #[validate(custom(function = "validate_rule_value"))]
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_to: Option<String>,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionField {
    LinkRecurring,
    TransferAccount,
    Category,
    Payee,
    Notes,
    Cleared,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[validate(schema(function = "validate_action"))]
pub struct ActionData {
    pub field: ActionField,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring: Option<RuleRecurringData>,
}

/// The recurring action shares the ordinary rule's conditions and other actions.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuleRecurringData {
    Existing {
        id: String,
    },
    Schedule {
        name: Option<String>,
        cadence: crate::RecurringCadence,
        next_due: String,
    },
}

/// A rule as the list shows it. `editable` is false for a rule an Actual client wrote with
/// something this API cannot express: it is shown by its sentences and cannot be replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring_id: Option<String>,
    pub id: String,
    pub r#match: RuleMatch,
    pub conditions: Vec<ConditionData>,
    pub actions: Vec<ActionData>,
    pub summary: String,
    pub outcome: String,
    pub editable: bool,
    /// What is wrong with the rule as it stands, in sentences: its category is gone, or
    /// another rule with the same conditions sets a different one. Left out when nothing is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

impl ResponsableData for RuleData {}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleStoreData {
    pub r#match: RuleMatch,
    #[validate(
        nested,
        length(min = 1, max = 50, message = "A rule has 1 to 50 conditions")
    )]
    pub conditions: Vec<ConditionData>,
    #[validate(
        nested,
        length(min = 1, max = 50, message = "A rule has 1 to 50 actions")
    )]
    pub actions: Vec<ActionData>,
}

fn validate_action(action: &ActionData) -> Result<(), ValidationError> {
    match (&action.field, &action.recurring) {
        (ActionField::LinkRecurring, Some(RuleRecurringData::Existing { id }))
            if action.value.is_empty() =>
        {
            crate::validate::validate_id(id)
        }
        (ActionField::LinkRecurring, Some(RuleRecurringData::Schedule { next_due, name, .. }))
            if action.value.is_empty() =>
        {
            if let Some(name) = name {
                crate::validate::validate_name(name)?;
            }
            validate_rule_value(next_due)
        }
        (ActionField::LinkRecurring, _) | (_, Some(_)) => {
            Err(ValidationError::new("invalid recurring action"))
        }
        (_, None) => validate_rule_value(&action.value),
    }
}
