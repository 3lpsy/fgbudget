use serde::{Deserialize, Serialize};

use super::Id;

/// Whether every condition must hold or any one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Match {
    #[default]
    All,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionField {
    Payee,
    /// The payee text exactly as the bank sent it.
    ImportedPayee,
    ScheduledDate,
    Account,
    Amount,
    Notes,
}

impl ConditionField {
    pub const ALL: [Self; 6] = [
        Self::Payee,
        Self::ImportedPayee,
        Self::Account,
        Self::Amount,
        Self::Notes,
        Self::ScheduledDate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Payee => "Payee",
            Self::ImportedPayee => "Bank text",
            Self::Account => "Account",
            Self::Amount => "Amount",
            Self::Notes => "Notes",
            Self::ScheduledDate => "Scheduled date",
        }
    }

    /// The comparisons that make sense for the field, the first being its default.
    pub fn ops(self) -> &'static [ConditionOp] {
        match self {
            Self::Payee => &[
                ConditionOp::Is,
                ConditionOp::IsNot,
                ConditionOp::Contains,
                ConditionOp::StartsWith,
                ConditionOp::EndsWith,
                ConditionOp::DoesNotContain,
            ],
            Self::ScheduledDate => &[ConditionOp::Is],
            Self::Account => &[ConditionOp::Is, ConditionOp::IsNot],
            Self::ImportedPayee | Self::Notes => &[
                ConditionOp::Contains,
                ConditionOp::StartsWith,
                ConditionOp::EndsWith,
                ConditionOp::DoesNotContain,
                ConditionOp::Is,
                ConditionOp::IsNot,
            ],
            Self::Amount => &[
                ConditionOp::Is,
                ConditionOp::IsApprox,
                ConditionOp::GreaterThan,
                ConditionOp::LessThan,
                ConditionOp::IsBetween,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOp {
    Is,
    IsNot,
    Contains,
    DoesNotContain,
    StartsWith,
    EndsWith,
    IsBetween,
    IsApprox,
    GreaterThan,
    LessThan,
}

impl ConditionOp {
    pub fn is_text_match(self) -> bool {
        matches!(
            self,
            Self::Contains | Self::DoesNotContain | Self::StartsWith | Self::EndsWith
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsApprox => "is approximately",
            Self::IsNot => "is not",
            Self::DoesNotContain => "does not contain",
            Self::StartsWith => "starts with",
            Self::EndsWith => "ends with",
            Self::IsBetween => "is between",
            Self::Contains => "contains",
            Self::GreaterThan => "is greater than",
            Self::LessThan => "is less than",
        }
    }
}

/// One test of a rule. `value` is a payee or account id, an amount in minor units written as
/// a decimal integer, or text, as `field` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub field: ConditionField,
    pub op: ConditionOp,
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_to: Option<String>,
}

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

impl ActionField {
    pub const ALL: [Self; 6] = [
        Self::Category,
        Self::Payee,
        Self::TransferAccount,
        Self::Notes,
        Self::Cleared,
        Self::LinkRecurring,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::LinkRecurring => "Link to recurring item",
            Self::Category => "Set category",
            Self::Payee => "Set payee",
            Self::TransferAccount => "Transfer with account",
            Self::Notes => "Set notes",
            Self::Cleared => "Mark cleared",
        }
    }
}

/// What a matching transaction gets. `value` is a category or payee id, text, or `true` or
/// `false`, as `field` says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub field: ActionField,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring: Option<RuleRecurring>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring_id: Option<String>,
    pub id: Id,
    pub r#match: Match,
    pub conditions: Vec<Condition>,
    pub actions: Vec<Action>,
    /// The rule in words, with names in place of ids: `Payee is Harbor Hardware`.
    pub summary: String,
    /// What it does in words: `Set category Household`.
    pub outcome: String,
    /// False for a rule an Actual client wrote with something this editor has no word for:
    /// it is shown and may be deleted there, and saving it here would be refused.
    pub editable: bool,
    /// What is wrong with the rule as it stands, in sentences: its category is gone, or
    /// another rule with the same conditions sets a different one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleRecurring {
    Existing {
        id: String,
    },
    Schedule {
        name: Option<String>,
        cadence: super::RecurringCadence,
        next_due: String,
    },
}
