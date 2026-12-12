use chrono::NaiveDate;

use crate::text::find_dates;

const MAX_FOUND: usize = 8;

/// What plain patterns find in a receipt's text, with no model involved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepass {
    /// Amounts on lines labelled as a total, in cents, in the order they appear.
    pub totals: Vec<i64>,
    /// Unambiguous calendar dates, in the order they appear.
    pub dates: Vec<NaiveDate>,
}

/// Finds the obvious totals and dates: a line that says `total` (not a subtotal, tax, tip,
/// discount or count) followed by an amount with two decimal places, and dates such as
/// `2026-03-09` or `March 9, 2026`. It only reads; it never guesses.
pub fn prepass(text: &str) -> Prepass {
    let lines: Vec<&str> = text.lines().collect();
    let mut totals = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if totals.len() >= MAX_FOUND {
            break;
        }
        let Some(after_label) = total_label(line) else {
            continue;
        };
        // A table often puts the amount on the line below its label.
        let amount = last_amount(after_label).or_else(|| {
            let next = lines.get(index + 1)?;
            let is_bare = !next.chars().any(char::is_alphabetic);
            last_amount(next).filter(|_| is_bare)
        });
        if let Some(amount) = amount.filter(|amount| !totals.contains(amount)) {
            totals.push(amount);
        }
    }
    Prepass {
        totals,
        dates: find_dates(text, MAX_FOUND),
    }
}

// The text after the word `total`, when the line is labelled as the receipt's total.
fn total_label(line: &str) -> Option<&str> {
    let lower = line.to_ascii_lowercase();
    let at = lower.find("total")?;
    let before = lower[..at].trim_end_matches([' ', '-']);
    let after = &lower[at + "total".len()..];
    let is_other = before.ends_with("sub")
        || ["tax", "tip", "sav", "discount", "item", "point", "before"]
            .iter()
            .any(|word| after.trim_start().starts_with(*word) || before.ends_with(*word));
    // `lower` has the same byte offsets as `line`.
    (!is_other).then(|| &line[at + "total".len()..])
}

/// The last `1,234.56`-shaped amount on a line, in cents.
pub fn last_amount(line: &str) -> Option<i64> {
    line.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .filter_map(cents)
        .next_back()
}

// Digits with optional thousands commas, a point and exactly two decimals; no float.
fn cents(token: &str) -> Option<i64> {
    let token = token.trim_matches(['.', ',']);
    let (whole, fraction) = token.split_once('.')?;
    let is_grouped = whole.split(',').enumerate().all(|(index, group)| {
        let is_sized = if index == 0 {
            (1..=3).contains(&group.len())
        } else {
            group.len() == 3
        };
        is_sized && group.bytes().all(|byte| byte.is_ascii_digit())
    });
    let is_plain = !whole.is_empty() && whole.bytes().all(|byte| byte.is_ascii_digit());
    let is_fraction = fraction.len() == 2 && fraction.bytes().all(|byte| byte.is_ascii_digit());
    if !(is_grouped || is_plain) || !is_fraction {
        return None;
    }
    let digits: String = whole.chars().filter(char::is_ascii_digit).collect();
    let whole: i64 = digits.parse().ok()?;
    let fraction: i64 = fraction.parse().ok()?;
    whole.checked_mul(100)?.checked_add(fraction)
}
