use std::sync::LazyLock;

use chrono::NaiveDate;
use fgbudget_receipts::extract::{first_named_date, last_amount};
use fgbudget_reference::NumericDates;
use regex::Regex;

/// The most entries one document gives a job.
pub const MAX_ENTRIES: usize = 5_000;

// The word order, an optional label, then a token with a digit in it.
static ORDER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\border\s*(?:number|no\.?|num|id|#)?\s*[:#]?\s*#?\s*([a-z0-9][a-z0-9-]{3,31})\b",
    )
    .ok()
});

/// One line of a document that names a purchase: a day, an amount and maybe an order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The line as written, trimmed.
    pub line: String,
    pub date: NaiveDate,
    /// Positive minor units, whichever way the money went.
    pub amount_minor: i64,
    /// Upper case.
    pub order: Option<String>,
}

fn order_number(line: &str) -> Option<String> {
    let pattern = ORDER.as_ref()?;
    pattern
        .captures_iter(line)
        .filter_map(|found| found.get(1))
        .map(|token| token.as_str().to_ascii_uppercase())
        .find(|token| token.bytes().any(|byte| byte.is_ascii_digit()))
}

/// Each line needs a named, ISO or budget-formatted day and an amount with two decimals.
pub fn entries(text: &str, dates: NumericDates) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let date = dates.find(line).or_else(|| first_named_date(line))?;
            let amount_minor = last_amount(line).filter(|amount| *amount > 0)?;
            Some(Entry {
                line: line.to_owned(),
                date,
                amount_minor,
                order: order_number(line),
            })
        })
        .take(MAX_ENTRIES)
        .collect()
}
