use chrono::NaiveDate;
use fgbudget_categorizer::{clean, json_text};
use fgbudget_receipts::extract::{minor_digits, parse_minor};
use serde::Deserialize;

use super::schema::{MAX_CHARGES, MAX_LINE_CHARS, MAX_LINES, MAX_MERCHANT_CHARS, MAX_ORDER_CHARS};
use crate::patterns::is_near;
use crate::{Found, Line, ReadError, Reading, Source};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    is_purchase: bool,
    is_refund: bool,
    merchant: Option<String>,
    total: Option<String>,
    currency: Option<String>,
    date: Option<String>,
    order_number: Option<String>,
    lines: Vec<ReplyLine>,
    charges: Vec<ReplyLine>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyLine {
    text: String,
    amount: String,
}

// Every entry parsed, or none: a list missing one would not add up.
fn entries(replied: Vec<ReplyLine>, most: usize, digits: u32) -> Option<Vec<Line>> {
    if replied.len() > most {
        return None;
    }
    replied
        .into_iter()
        .map(|line| {
            Some(Line {
                text: text(Some(line.text), MAX_LINE_CHARS)?,
                amount: parse_minor(&line.amount, digits).ok()?,
            })
        })
        .collect()
}

fn text(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|value| clean(&value, max))
        .filter(|value| !value.is_empty())
}

/// A reply checked field by field. A fact outside its bounds is dropped, never repaired; a
/// reply that is not the shape asked for is refused whole.
pub(crate) fn reading(content: &str, received: NaiveDate) -> Result<Reading, ReadError> {
    let reply: Reply =
        serde_json::from_str(json_text(content)).map_err(|_| ReadError::Reply("not the schema"))?;
    // A model may call a refund no purchase: either flag means money moved.
    if !reply.is_purchase && !reply.is_refund {
        return Ok(Reading::default());
    }
    let currency = reply
        .currency
        .as_deref()
        .filter(|code| code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase()));
    let digits = minor_digits(currency.unwrap_or("USD"));
    let total = reply
        .total
        .as_deref()
        .and_then(|total| parse_minor(total, digits).ok())
        .filter(|total| *total > 0);
    let date = reply
        .date
        .as_deref()
        .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
        .filter(|day| is_near(*day, received));
    let lines = entries(reply.lines, MAX_LINES, digits);
    let extra = entries(reply.charges, MAX_CHARGES, digits).and_then(|charges| {
        charges
            .iter()
            .map(|charge| charge.amount)
            .try_fold(0_i64, i64::checked_add)
    });
    let found = |value| Found::new(value, Source::Model);
    Ok(Reading {
        merchant: text(reply.merchant, MAX_MERCHANT_CHARS).map(found),
        amount: total
            .map(|total| Found::new(if reply.is_refund { total } else { -total }, Source::Model)),
        date: date.map(|day| Found::new(day, Source::Model)),
        order_number: text(reply.order_number, MAX_ORDER_CHARS).map(found),
        lines: lines.unwrap_or_default(),
        extra,
    })
}
