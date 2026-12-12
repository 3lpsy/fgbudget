use serde_json::Value;

use super::op::ConditionOp;
use super::operand::{compile_pattern, extract_tags, is_truthy, js_string};
use super::rule::Mappings;
use super::test_kind::{Test, err};
use crate::error::{RuleError, RuleErrorKind as Kind};

fn array<'a>(value: &'a Value, name: &str) -> Result<&'a Vec<Value>, RuleError> {
    value.as_array().ok_or_else(|| {
        err(
            Kind::NoEmptyArray,
            format!("oneOf must have an array value (field: {name})"),
        )
    })
}

pub(super) fn string_test(op: ConditionOp, value: &Value, name: &str) -> Result<Test, RuleError> {
    use ConditionOp::*;
    if matches!(op, OneOf | NotOneOf) {
        let mut values = Vec::new();
        for item in array(value, name)?.iter().filter(|item| is_truthy(item)) {
            // Upstream lower-cases each truthy element and crashes on one that is not a string.
            let text = item.as_str().ok_or_else(|| {
                err(
                    Kind::Unsupported,
                    format!("oneOf holds a non-string (field: {name})"),
                )
            })?;
            values.push(text.to_lowercase());
        }
        return Ok(Test::OneOf {
            values,
            other: false,
            negate: op == NotOneOf,
        });
    }
    let text = value.as_str().ok_or_else(|| {
        err(
            Kind::NotString,
            format!("Invalid string value (field: {name})"),
        )
    })?;
    if text.is_empty() && !matches!(op, Is | IsNot) {
        return Err(err(
            Kind::NoEmptyString,
            format!("{name} must have non-empty string"),
        ));
    }
    Ok(match op {
        // Tags keep their case until matching; every other operand is stored lower-cased.
        HasTags | HasAnyTag => Test::Tags {
            tags: extract_tags(text)
                .iter()
                .map(|tag| tag.to_lowercase())
                .collect(),
            any: op == HasAnyTag,
        },
        Matches => {
            let pattern = text.to_lowercase();
            match crate::PlainOp::read_literal_pattern(&pattern) {
                Some((crate::PlainOp::StartsWith, text)) => Test::StartsWith(text),
                Some((crate::PlainOp::EndsWith, text)) => Test::EndsWith(text),
                _ => Test::Matches(compile_pattern(&pattern)),
            }
        }
        Contains | DoesNotContain => Test::Contains {
            needle: text.to_lowercase(),
            negate: op == DoesNotContain,
        },
        _ => Test::Is {
            operand: Some(text.to_lowercase()),
            unequal: false,
            negate: op == IsNot,
        },
    })
}

pub(super) fn id_test(
    op: ConditionOp,
    value: &Value,
    name: &str,
    mappings: &Mappings,
) -> Result<Test, RuleError> {
    use ConditionOp::*;
    let mapped = |id: &str| mappings.get(id).cloned().unwrap_or_else(|| id.to_owned());
    Ok(match op {
        And => {
            array(value, name)?;
            Test::Never
        }
        OneOf | NotOneOf => {
            let list = array(value, name)?;
            Test::OneOf {
                // Only a string element can equal a field value.
                values: list.iter().filter_map(Value::as_str).map(mapped).collect(),
                other: list.iter().any(|item| !item.is_string()),
                negate: op == NotOneOf,
            }
        }
        OnBudget | OffBudget => Test::Budget {
            off: op == OffBudget,
        },
        Matches => Test::Matches(compile_pattern(&js_string(value, name)?)),
        Contains | DoesNotContain => Test::Contains {
            needle: js_string(value, name)?,
            negate: op == DoesNotContain,
        },
        _ => Test::Is {
            operand: value.as_str().map(mapped),
            unequal: !value.is_string() && !value.is_null(),
            negate: op == IsNot,
        },
    })
}
