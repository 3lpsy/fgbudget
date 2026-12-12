use chrono::{Datelike, Days, NaiveDate};

use super::{number, text};
use crate::compile::{Condition, ConditionOp, DateOperand, Test};
use crate::model::Field;
use crate::recur::parse_day;
use crate::{Slot, Transaction};

// How far `isapprox` reaches on either side of a date.
const APPROX_DAYS: u64 = 2;

impl Condition {
    /// Upstream's `Condition.eval`. `offbudget` is the flag of the account the transaction had
    /// before any rule ran, `None` when that account is unknown.
    pub fn is_match(&self, transaction: &Transaction, offbudget: Option<bool>) -> bool {
        let t = transaction;
        match &self.test {
            Test::Never => false,
            Test::Budget { off } => offbudget == Some(*off),
            Test::Bool(expected) => {
                let slot = match self.field {
                    Field::Cleared => t.cleared.value(),
                    Field::Reconciled => t.reconciled.value(),
                    Field::Transfer => t.transfer.value(),
                    _ => t.parent.value(),
                };
                slot == Some(expected)
            }
            Test::Number {
                operand,
                inflow,
                outflow,
            } => number::is_match(self.op, *operand, *inflow, *outflow, &t.amount),
            Test::Date(operand) => is_date_match(self.op, operand, &t.date),
            test => match self.field {
                // A string field that is missing or null reads as the empty string.
                Field::ImportedPayee => is_text_met(test, &t.imported_payee, true),
                Field::PayeeName => is_text_met(test, &t.payee_name, true),
                Field::Notes => is_text_met(test, &t.notes, true),
                Field::Payee => is_text_met(test, &t.payee, false),
                Field::Category => is_text_met(test, &t.category, false),
                Field::CategoryGroup => is_text_met(test, &t.category_group, false),
                _ => is_text_met(test, &t.account, false),
            },
        }
    }
}

fn is_text_met(test: &Test, slot: &Slot<String>, is_string: bool) -> bool {
    match slot {
        Slot::Value(value) => text::is_match(test, Some(&value.to_lowercase())),
        _ if is_string => text::is_match(test, Some("")),
        Slot::Null => text::is_match(test, None),
        // A missing id field matches nothing, not even "is not".
        Slot::Absent => false,
    }
}

fn is_date_match(op: ConditionOp, operand: &DateOperand, slot: &Slot<String>) -> bool {
    let Some(text) = slot.value() else {
        return false;
    };
    let Some(day) = parse_day(text) else {
        return false;
    };
    let near = |target: NaiveDate| {
        let reach = Days::new(APPROX_DAYS);
        target.checked_sub_days(reach).is_some_and(|low| day >= low)
            && target
                .checked_add_days(reach)
                .is_some_and(|high| day <= high)
    };
    match (operand, op) {
        (DateOperand::Recur(schedule), ConditionOp::Is) => schedule.is_on(day),
        (DateOperand::Recur(schedule), _) => schedule.is_near(day, APPROX_DAYS),
        (DateOperand::Day(target), ConditionOp::Is) => day == *target,
        (DateOperand::Day(target), ConditionOp::IsApprox) => near(*target),
        (DateOperand::Day(target), ConditionOp::Gt) => day > *target,
        (DateOperand::Day(target), ConditionOp::Gte) => day >= *target,
        (DateOperand::Day(target), ConditionOp::Lt) => day < *target,
        (DateOperand::Day(target), ConditionOp::Lte) => day <= *target,
        (DateOperand::Month(month), _) => *month == format!("{:04}-{:02}", day.year(), day.month()),
        (DateOperand::Year(year), _) => *year == format!("{:04}", day.year()),
        _ => false,
    }
}
