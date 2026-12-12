use serde_json::{Map, Value};

use super::operand::is_truthy;
use super::rule::Mappings;
use crate::error::{RuleError, RuleErrorKind as Kind};
use crate::model::{Field, FieldType, Item};

/// How a `set-split-amount` action sizes its split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitMethod {
    FixedAmount,
    FixedPercent,
    Remainder,
    Formula,
    /// A method this release does not know: the split is made and its amount left alone.
    Other,
}

/// A value upstream computes at run time. fgbudget evaluates neither and skips the action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dynamic {
    /// `options.template`, a Handlebars template.
    Template,
    /// `options.formula`, a spreadsheet formula. It wins over a template.
    Formula,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ActionKind {
    Set {
        field: Field,
        value: Value,
        dynamic: Option<Dynamic>,
    },
    SetSplitAmount {
        method: SplitMethod,
        value: Value,
    },
    LinkSchedule {
        value: Value,
    },
    PrependNotes {
        value: Value,
    },
    AppendNotes {
        value: Value,
    },
    DeleteTransaction,
}

/// One validated action of a rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub kind: ActionKind,
    /// 0 acts on the transaction itself, `n` on its n-th split.
    pub split_index: u32,
}

fn option<'a>(spec: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    spec.get("options")
        .and_then(|options| options.get(key))
        .filter(|v| is_truthy(v))
}

impl Action {
    pub(crate) fn compile(item: &Item, mappings: &Mappings) -> Result<Self, RuleError> {
        let spec = item.object()?;
        let op = spec.get("op").and_then(Value::as_str).unwrap_or_default();
        let name = spec
            .get("field")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let value = spec.get("value").cloned().unwrap_or(Value::Null);
        let kind = match op {
            "set" => {
                let field = Field::from_stored(name).ok_or_else(|| {
                    RuleError::new(Kind::Internal, format!("Invalid field for action: {name}"))
                })?;
                let dynamic = if option(spec, "formula").is_some() {
                    Some(Dynamic::Formula)
                } else {
                    option(spec, "template").map(|_| Dynamic::Template)
                };
                // Ids are followed through the mapping tables, as upstream's `migrateIds` does.
                let value = match value.as_str().and_then(|id| mappings.get(id)) {
                    Some(target) if field.field_type() == FieldType::Id => {
                        Value::String(target.clone())
                    }
                    _ => value,
                };
                ActionKind::Set {
                    field,
                    value,
                    dynamic,
                }
            }
            "set-split-amount" => ActionKind::SetSplitAmount {
                method: match option(spec, "method").and_then(Value::as_str) {
                    Some("fixed-amount") => SplitMethod::FixedAmount,
                    Some("fixed-percent") => SplitMethod::FixedPercent,
                    Some("remainder") => SplitMethod::Remainder,
                    Some("formula") => SplitMethod::Formula,
                    _ => SplitMethod::Other,
                },
                value,
            },
            "link-schedule" => ActionKind::LinkSchedule { value },
            "prepend-notes" => ActionKind::PrependNotes { value },
            "append-notes" => ActionKind::AppendNotes { value },
            "delete-transaction" => ActionKind::DeleteTransaction,
            _ => {
                return Err(RuleError::new(
                    Kind::Internal,
                    format!("Invalid action operation: {op}"),
                ));
            }
        };
        // Upstream checks this for every operation, whatever it does with the field.
        if Field::from_stored(name) == Some(Field::Account)
            && !spec.get("value").is_some_and(is_truthy)
        {
            return Err(RuleError::new(
                Kind::NoNull,
                format!("Field cannot be empty: {name}"),
            ));
        }
        Ok(Self {
            kind,
            split_index: split_index(spec)?,
        })
    }
}

/// `options.splitIndex`: missing or falsy is the transaction itself.
fn split_index(spec: &Map<String, Value>) -> Result<u32, RuleError> {
    let Some(index) = option(spec, "splitIndex") else {
        return Ok(0);
    };
    index
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| {
            RuleError::new(
                Kind::Unsupported,
                format!("Split index is not a positive integer: {index}"),
            )
        })
}
