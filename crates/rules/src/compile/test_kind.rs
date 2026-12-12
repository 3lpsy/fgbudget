use chrono::NaiveDate;
use regex::Regex;

use crate::error::{RuleError, RuleErrorKind as Kind};
use crate::recur::Schedule;

#[derive(Debug, Clone)]
pub(crate) enum DateOperand {
    Day(NaiveDate),
    Month(String),
    Year(String),
    Recur(Schedule),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum NumberOperand {
    Literal(f64),
    Between(f64, f64),
}

/// A condition's value, checked and normalized the way upstream's `Condition` constructor does.
#[derive(Debug, Clone)]
pub(crate) enum Test {
    Never,
    Budget {
        off: bool,
    },
    /// `None` is a null operand; `unequal` is an id operand no field value can equal.
    Is {
        operand: Option<String>,
        unequal: bool,
        negate: bool,
    },
    Contains {
        needle: String,
        negate: bool,
    },
    StartsWith(String),
    EndsWith(String),
    Matches(Option<Regex>),
    /// `other` marks an id list that also held something other than a string.
    OneOf {
        values: Vec<String>,
        other: bool,
        negate: bool,
    },
    Tags {
        tags: Vec<String>,
        any: bool,
    },
    Date(DateOperand),
    Number {
        operand: NumberOperand,
        inflow: bool,
        outflow: bool,
    },
    Bool(bool),
}

pub(super) fn err(kind: Kind, detail: String) -> RuleError {
    RuleError::new(kind, detail)
}
