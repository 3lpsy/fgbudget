use serde_json::Value;

use super::op::ConditionOp;
use super::rule::Mappings;
use super::scalar_test::{date_operand, number_test};
use super::test_kind::{Test, err};
use super::text_test::{id_test, string_test};
use crate::error::{RuleError, RuleErrorKind as Kind};
use crate::model::{Field, FieldType, Item};

/// One validated condition of a rule.
#[derive(Debug, Clone)]
pub struct Condition {
    pub field: Field,
    pub op: ConditionOp,
    pub(crate) test: Test,
}

impl Condition {
    pub(crate) fn compile(item: &Item, mappings: &Mappings) -> Result<Self, RuleError> {
        let spec = item.object()?;
        let name = spec
            .get("field")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let field = Field::from_stored(name)
            .filter(|field| field.field_type() != FieldType::Saved)
            .ok_or_else(|| err(Kind::Internal, format!("Invalid condition field: {name}")))?;
        let op_name = spec.get("op").and_then(Value::as_str).unwrap_or_default();
        let op = ConditionOp::from_name(op_name)
            .filter(|op| op.is_valid_for(field))
            .ok_or_else(|| {
                err(
                    Kind::Internal,
                    format!("Invalid condition operator: {op_name} ({name})"),
                )
            })?;
        let value = spec.get("value").unwrap_or(&Value::Null);
        let test = match field.field_type() {
            FieldType::String => string_test(op, value, name)?,
            FieldType::Id => id_test(op, value, name, mappings)?,
            FieldType::Date => Test::Date(date_operand(op, value, name)?),
            FieldType::Number => number_test(op, value, spec.get("options"), name)?,
            _ => match value {
                Value::Bool(b) => Test::Bool(*b),
                Value::Null => {
                    return Err(err(Kind::NoNull, format!("Field cannot be empty: {name}")));
                }
                _ => {
                    return Err(err(
                        Kind::NotBoolean,
                        format!("Value must be a boolean ({name})"),
                    ));
                }
            },
        };
        Ok(Self { field, op, test })
    }
}
