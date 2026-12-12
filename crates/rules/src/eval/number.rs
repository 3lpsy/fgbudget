use crate::Slot;
use crate::compile::{ConditionOp, NumberOperand};

/// JavaScript's `Math.round`: halves go toward positive infinity.
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

// Condition numbers are JSON numbers and upstream compares them as doubles. An amount is an
// integer and exact as a double up to 2^53, so the comparison here is upstream's own.
pub(crate) fn is_match(
    op: ConditionOp,
    operand: NumberOperand,
    inflow: bool,
    outflow: bool,
    amount: &Slot<i64>,
) -> bool {
    let mut value = match amount {
        Slot::Absent => return false,
        Slot::Null => None,
        Slot::Value(n) => Some(*n as f64),
    };
    if outflow {
        if value.is_some_and(|v| v > 0.0) {
            return false;
        }
        // Negating null gives zero in JavaScript, so a null amount becomes a number here.
        value = Some(-value.unwrap_or(0.0));
    } else if inflow && value.is_some_and(|v| v < 0.0) {
        return false;
    }
    // In a range comparison JavaScript reads null as zero.
    let coerced = value.unwrap_or(0.0);
    match (op, operand) {
        (ConditionOp::Is, NumberOperand::Literal(n)) => value == Some(n),
        (ConditionOp::IsApprox, NumberOperand::Literal(n)) => {
            let threshold = js_round(n.abs() * 0.075);
            coerced >= n - threshold && coerced <= n + threshold
        }
        (ConditionOp::IsBetween, NumberOperand::Between(a, b)) => {
            coerced >= a.min(b) && coerced <= a.max(b)
        }
        (ConditionOp::Gt, NumberOperand::Literal(n)) => value.is_some_and(|v| v > n),
        (ConditionOp::Gte, NumberOperand::Literal(n)) => value.is_some_and(|v| v >= n),
        (ConditionOp::Lt, NumberOperand::Literal(n)) => value.is_some_and(|v| v < n),
        (ConditionOp::Lte, NumberOperand::Literal(n)) => value.is_some_and(|v| v <= n),
        _ => false,
    }
}
