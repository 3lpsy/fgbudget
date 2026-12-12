//! The arguments many tools share, worded once.

use fgbudget_actual_math::MAX_AMOUNT;

use crate::schema::{Format, ID, Prop, Value, text};

/// The most rows a tool's page holds, and how many it holds when not asked.
pub const MAX_PAGE_ROWS: u32 = 100;
pub const DEFAULT_PAGE_ROWS: u32 = 25;

pub(crate) const BUDGET: Prop = Prop::optional(
    "budget",
    "The budget's id from list_budgets. Left out: the caller's default or only budget.",
    ID,
);

pub(crate) const SIZE: Prop = Prop::optional(
    "size",
    "Rows on the page, 25 when left out.",
    Value::Integer {
        min: 1,
        max: MAX_PAGE_ROWS as i64,
    },
);

pub(crate) const AFTER: Prop = Prop::optional(
    "after",
    "The previous page's `next`, to read the page after it.",
    Value::Text {
        min: 1,
        max: 2048,
        format: Format::Plain,
    },
);

/// The transactions' cursor is shorter than the other lists'.
pub(crate) const TRANSACTIONS_AFTER: Prop = Prop::optional(
    "after",
    "The previous page's `next`, to read the page after it.",
    Value::Text {
        min: 1,
        max: 256,
        format: Format::Plain,
    },
);

pub(crate) const SEARCH: Prop = Prop::optional(
    "search",
    "Text to look for, without regard to case. Blank narrows nothing.",
    text(200),
);

pub(crate) const NOTE: Prop = Prop::optional(
    "note",
    "Why the change is suggested, shown to the person who decides. At most 500 characters.",
    text(500),
);

/// An amount in minor units (cents), as far as Actual's arithmetic goes either way.
pub(crate) const AMOUNT: Value = Value::Integer {
    min: -MAX_AMOUNT,
    max: MAX_AMOUNT,
};
