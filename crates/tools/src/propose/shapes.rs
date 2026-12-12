//! The nested objects a proposal carries: a rule and a transaction, as the API takes them.

use fgbudget_actual_math::MAX_AMOUNT;

use crate::props::AMOUNT;
use crate::schema::{DATE, ID, Prop, Value, text, words};

const RULE_VALUE: Value = words(10_000);

const CONDITION_PROPS: &[Prop] = &[
    Prop::required(
        "field",
        "What the condition reads.",
        Value::Choice(&["payee", "imported_payee", "account", "amount", "notes"]),
    ),
    Prop::required(
        "op",
        "How it compares.",
        Value::Choice(&[
            "is",
            "is_not",
            "contains",
            "greater_than",
            "less_than",
            "starts_with",
            "ends_with",
            "does_not_contain",
            "is_between",
        ]),
    ),
    Prop::required(
        "value",
        "An id for payee and account, minor units for amount, else text.",
        RULE_VALUE,
    ),
    Prop::optional(
        "value_to",
        "Inclusive upper bound for an amount range, in signed minor units.",
        RULE_VALUE,
    ),
];
const CONDITION: Value = Value::Object(CONDITION_PROPS);

const ACTION_PROPS: &[Prop] = &[
    Prop::required(
        "field",
        "What the action sets.",
        Value::Choice(&["category", "payee", "notes", "cleared", "transfer_account"]),
    ),
    Prop::required(
        "value",
        "An id for category and payee, `true` or `false` for cleared, else text.",
        RULE_VALUE,
    ),
];
const ACTION: Value = Value::Object(ACTION_PROPS);

const RULE_PROPS: &[Prop] = &[
    Prop::required(
        "match",
        "Whether all conditions must hold or any one.",
        Value::Choice(&["all", "any"]),
    ),
    Prop::required(
        "conditions",
        "1 to 50 conditions.",
        Value::List {
            item: &CONDITION,
            min: 1,
            max: 50,
        },
    ),
    Prop::required(
        "actions",
        "1 to 50 actions.",
        Value::List {
            item: &ACTION,
            min: 1,
            max: 50,
        },
    ),
];
pub(super) const RULE: Value = Value::Object(RULE_PROPS);

const SPLIT_PROPS: &[Prop] = &[
    Prop::maybe("category_id", "The part's category, null for none.", ID),
    Prop::required("amount", "Minor units: spending is negative.", AMOUNT),
    Prop::optional("notes", "The part's notes.", text(10_000)),
];
const SPLIT: Value = Value::Object(SPLIT_PROPS);

const TRANSACTION_PROPS: &[Prop] = &[
    Prop::required("date", "The day, YYYY-MM-DD.", DATE),
    Prop::required("account_id", "The account it is in.", ID),
    Prop::required(
        "payee_name",
        "The payee as typed: an existing payee's name, a new one, or empty for none.",
        text(255),
    ),
    Prop::maybe("category_id", "The category, null for none.", ID),
    Prop::required("amount", "Minor units: spending is negative.", AMOUNT),
    Prop::required("notes", "Notes, empty for none.", text(10_000)),
    Prop::required("cleared", "Whether the bank has it.", Value::Boolean),
    Prop::maybe(
        "transfer_account_id",
        "For a transfer, the other account; null otherwise.",
        ID,
    ),
    Prop::required(
        "splits",
        "Up to 100 parts that add up to the amount; empty for none.",
        Value::List {
            item: &SPLIT,
            min: 0,
            max: 100,
        },
    ),
];
pub(super) const TRANSACTION: Value = Value::Object(TRANSACTION_PROPS);

/// A budgeted amount: never below zero.
pub(super) const BUDGETED: Value = Value::Integer {
    min: 0,
    max: MAX_AMOUNT,
};
