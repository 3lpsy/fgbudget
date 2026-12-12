use std::sync::LazyLock;

use chrono::{Days, NaiveDate};
use fgbudget_categorizer::clean;
use fgbudget_receipts::extract::{last_amount, prepass};
use regex::Regex;

use crate::{Found, Input, Reading, Source};

const MAX_MERCHANT_CHARS: usize = 120;
const DAYS_BEFORE: u64 = 60;

// The word order, an optional label, then a token with a digit in it.
static ORDER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\border\s*(?:number|no\.?|num|id|#)?\s*[:#]?\s*#?\s*([a-z0-9][a-z0-9-]{3,31})\b",
    )
    .ok()
});

const PAID_LABELS: [&str; 5] = [
    "amount charged",
    "you paid",
    "amount paid",
    "payment of",
    "charged",
];

/// What patterns alone find. Nothing here guesses: a total two lines disagree on is no total.
pub fn patterns(input: &Input<'_>) -> Reading {
    let found = prepass(input.text);
    let amount = match found.totals.as_slice() {
        [total] => Some(*total),
        [] => paid_line(input.text),
        _ => None,
    };
    let date = found
        .dates
        .into_iter()
        .find(|day| is_near(*day, input.received));
    Reading {
        merchant: merchant(input).map(|name| Found::new(name, Source::Pattern)),
        amount: amount
            .filter(|cents| *cents > 0)
            .map(|cents| Found::new(signed(cents, input), Source::Pattern)),
        date: date.map(|day| Found::new(day, Source::Pattern)),
        order_number: order_number(input).map(|order| Found::new(order, Source::Pattern)),
        lines: Vec::new(),
        extra: None,
    }
}

/// Within 60 days before the day the message arrived, or the day after.
pub(crate) fn is_near(day: NaiveDate, received: NaiveDate) -> bool {
    let first = received.checked_sub_days(Days::new(DAYS_BEFORE));
    let last = received.checked_add_days(Days::new(1));
    first.is_some_and(|first| day >= first) && last.is_some_and(|last| day <= last)
}

// The amount on the first line that says it was paid or charged.
fn paid_line(text: &str) -> Option<i64> {
    text.lines().find_map(|line| {
        let lower = line.to_ascii_lowercase();
        let at = PAID_LABELS
            .iter()
            .find_map(|label| lower.find(label).map(|at| at + label.len()))?;
        // `lower` has the same byte offsets as `line`.
        last_amount(line.get(at..)?)
    })
}

fn order_number(input: &Input<'_>) -> Option<String> {
    let pattern = ORDER.as_ref()?;
    [input.subject, input.text].into_iter().find_map(|text| {
        pattern
            .captures_iter(text)
            .filter_map(|found| found.get(1))
            .map(|token| token.as_str().to_ascii_uppercase())
            .find(|token| token.bytes().any(|byte| byte.is_ascii_digit()))
    })
}

// The sender's display name, else the name in its domain: `shop` in `orders@shop.example`.
fn merchant(input: &Input<'_>) -> Option<String> {
    let named = input
        .sender_name
        .map(|name| clean(name.trim_matches(['"', '\'']), MAX_MERCHANT_CHARS))
        .filter(|name| !name.is_empty() && !name.contains('@'));
    named.or_else(|| {
        let domain = input.sender?.rsplit_once('@')?.1;
        let labels: Vec<&str> = domain
            .split('.')
            .filter(|label| !label.is_empty())
            .collect();
        let label = match labels.as_slice() {
            [.., name, _] => *name,
            [name] => *name,
            [] => return None,
        };
        let mut letters = label.chars();
        let first = letters.next()?.to_uppercase();
        Some(clean(
            &format!("{first}{}", letters.as_str()),
            MAX_MERCHANT_CHARS,
        ))
    })
}

// A purchase leaves the account; a refund brings money back. Only the subject and the amount's
// own line decide it: a "refund policy" footer on an ordinary receipt says nothing of its sign.
fn signed(cents: i64, input: &Input<'_>) -> i64 {
    let lines: Vec<&str> = input.text.lines().collect();
    let is_amount_line = |index: usize| {
        let next = lines.get(index + 1).copied().unwrap_or_default();
        let is_bare = !next.chars().any(char::is_alphabetic);
        last_amount(lines[index]) == Some(cents) || (is_bare && last_amount(next) == Some(cents))
    };
    let is_refund = is_refund_text(input.subject)
        || (0..lines.len()).any(|index| is_refund_text(lines[index]) && is_amount_line(index));
    if is_refund { cents } else { -cents }
}

// A word of the refund family; `non-refundable` is a policy, not a refund.
fn is_refund_text(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .map(str::to_lowercase)
        .any(|word| word.starts_with("refund") && word != "refundable")
}
