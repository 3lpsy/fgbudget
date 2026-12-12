use chrono::NaiveDate;
use serde_json::Value;

use super::op::ConditionOp;
use super::operand::is_truthy;
use super::test_kind::{DateOperand, NumberOperand, Test, err};
use crate::error::{RuleError, RuleErrorKind as Kind};
use crate::recur::Schedule;

pub(super) fn date_operand(
    op: ConditionOp,
    value: &Value,
    name: &str,
) -> Result<DateOperand, RuleError> {
    use ConditionOp::*;
    let bad = |what: &str| err(Kind::DateFormat, format!("{what} (field: {name})"));
    let operand = match value {
        Value::Null => return Err(err(Kind::NoNull, format!("Field cannot be empty: {name}"))),
        Value::String(text) => parse_date_string(text).ok_or_else(|| bad("Invalid date format"))?,
        Value::Object(map) if map.get("frequency").is_some_and(|f| !f.is_null()) => {
            DateOperand::Recur(Schedule::parse(value)?)
        }
        _ => return Err(bad("Invalid date format")),
    };
    let allowed = matches!(
        (&operand, op),
        (DateOperand::Day(_), _) | (_, Is) | (DateOperand::Recur(_), IsApprox)
    );
    if allowed {
        Ok(operand)
    } else {
        Err(bad("Invalid date value for the operator"))
    }
}

/// Upstream's `parseDateString`: a day, a month or a year, told apart by length.
fn parse_date_string(text: &str) -> Option<DateOperand> {
    let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
    match text.len() {
        10 => day(text).map(DateOperand::Day),
        7 => day(&format!("{text}-01")).map(|_| DateOperand::Month(text.to_owned())),
        4 => day(&format!("{text}-01-01")).map(|_| DateOperand::Year(text.to_owned())),
        _ => None,
    }
}

pub(super) fn number_test(
    op: ConditionOp,
    value: &Value,
    options: Option<&Value>,
    name: &str,
) -> Result<Test, RuleError> {
    let not_number = || err(Kind::NotNumber, format!("Value must be a number ({name})"));
    let operand = match value {
        Value::Null => return Err(err(Kind::NoNull, format!("Field cannot be empty: {name}"))),
        Value::Number(n) => NumberOperand::Literal(n.as_f64().ok_or_else(not_number)?),
        Value::Object(map) => {
            let side = |key: &str| map.get(key).and_then(Value::as_f64).ok_or_else(not_number);
            NumberOperand::Between(side("num1")?, side("num2")?)
        }
        _ => return Err(not_number()),
    };
    if matches!(operand, NumberOperand::Between(..)) != (op == ConditionOp::IsBetween) {
        return Err(err(
            Kind::NumberFormat,
            format!("Invalid value for the operator ({name})"),
        ));
    }
    let flag = |key: &str| options.and_then(|o| o.get(key)).is_some_and(is_truthy);
    Ok(Test::Number {
        operand,
        inflow: flag("inflow"),
        outflow: flag("outflow"),
    })
}
