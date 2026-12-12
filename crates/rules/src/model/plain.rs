//! The plain form of a rule's items: what this server's rules API can show and edit. A rule
//! made only of plain items is one the API lists whole, and one the inbox may move.
use serde_json::{Map, Value};

use super::{Field, Item, RuleSpec};

/// The one option upstream's editor writes on every action: which part of a split it is for,
/// zero when there is no split.
const SPLIT_INDEX: &str = "splitIndex";

/// A comparison the API offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlainOp {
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

impl PlainOp {
    const ALL: [Self; 8] = [
        Self::Is,
        Self::IsNot,
        Self::IsApprox,
        Self::Contains,
        Self::DoesNotContain,
        Self::IsBetween,
        Self::GreaterThan,
        Self::LessThan,
    ];

    pub fn is_text_match(self) -> bool {
        matches!(
            self,
            Self::Contains | Self::DoesNotContain | Self::StartsWith | Self::EndsWith
        )
    }

    /// The word upstream stores.
    pub fn stored(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsNot => "isNot",
            Self::IsApprox => "isapprox",
            Self::DoesNotContain => "doesNotContain",
            Self::StartsWith | Self::EndsWith => "matches",
            Self::IsBetween => "isbetween",
            Self::Contains => "contains",
            Self::GreaterThan => "gt",
            Self::LessThan => "lt",
        }
    }

    /// Whether the API compares `field` this way. A field it has no condition for is never.
    pub fn is_allowed(self, field: Field) -> bool {
        use PlainOp::{GreaterThan, Is, IsBetween, IsNot, LessThan};
        match field {
            Field::Payee | Field::Account => matches!(self, Is | IsNot),
            Field::PayeeName => self.is_text_match(),
            Field::ImportedPayee | Field::Notes => {
                self.is_text_match() || matches!(self, Is | IsNot)
            }
            Field::Amount => matches!(
                self,
                Is | Self::IsApprox | GreaterThan | LessThan | IsBetween
            ),
            _ => false,
        }
    }
}

/// A stored condition in plain form. An amount is whole minor units, written as digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlainCondition {
    pub field: Field,
    pub op: PlainOp,
    pub value: String,
    pub value_to: Option<String>,
}

/// A stored `set` action in plain form. A cleared action's value is `true` or `false`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlainAction {
    pub field: Field,
    pub value: String,
}

// Options change what an item means (an inflow-only amount, a template, a later split part),
// and the API has no word for any of them.
fn plain_object(item: &Item) -> Option<&Map<String, Value>> {
    let object = item.json().as_object()?;
    let is_plain = match object.get("options") {
        None | Some(Value::Null) => true,
        Some(Value::Object(options)) => options
            .iter()
            .all(|(key, value)| key == SPLIT_INDEX && value.as_i64() == Some(0)),
        Some(_) => false,
    };
    is_plain.then_some(object)
}

// Whole minor units, however the client wrote the number.
fn whole(value: &Value) -> Option<i64> {
    let float = value.as_f64().filter(|float| float.fract() == 0.0);
    value.as_i64().or(float.map(|float| float as i64))
}

impl PlainCondition {
    /// The condition in plain form, or none when it says something the API cannot.
    pub fn read(item: &Item) -> Option<Self> {
        let stored = plain_object(item)?;
        let field = Field::from_stored(stored.get("field")?.as_str()?)?;
        let stored_op = stored.get("op")?.as_str()?;
        let value = stored.get("value")?;
        let (op, value, value_to) = if stored_op == "matches" {
            let (op, text) = PlainOp::read_literal_pattern(value.as_str()?)?;
            (op, text, None)
        } else {
            let op = PlainOp::ALL
                .into_iter()
                .find(|known| known.stored() == stored_op)?;
            match (field, op) {
                (Field::Amount, PlainOp::IsBetween) => {
                    let a = whole(value.get("num1")?)?;
                    let b = whole(value.get("num2")?)?;
                    (op, a.min(b).to_string(), Some(a.max(b).to_string()))
                }
                (Field::Amount, _) => (op, whole(value)?.to_string(), None),
                _ => (op, value.as_str()?.to_owned(), None),
            }
        };
        op.is_allowed(field).then_some(Self {
            field,
            op,
            value,
            value_to,
        })
    }
}

impl PlainAction {
    /// The action in plain form, or none when it does something the API cannot say.
    pub fn read(item: &Item) -> Option<Self> {
        let stored = plain_object(item)?;
        if stored.get("op")?.as_str()? != "set" {
            return None;
        }
        let value = stored.get("value")?;
        let field = Field::from_stored(stored.get("field")?.as_str()?)?;
        let value = match field {
            Field::Category | Field::Payee | Field::Notes => value.as_str()?.to_owned(),
            Field::Cleared => value.as_bool()?.to_string(),
            _ => return None,
        };
        Some(Self { field, value })
    }
}

impl RuleSpec {
    /// Whether every condition and action is plain, so the API can show and edit the rule
    /// whole. A rule without a condition or without an action is not.
    pub fn is_plain(&self) -> bool {
        !self.conditions.is_empty()
            && !self.actions.is_empty()
            && self
                .conditions
                .iter()
                .all(|item| PlainCondition::read(item).is_some())
            && self
                .actions
                .iter()
                .all(|item| PlainAction::read(item).is_some())
    }
}
