use chrono::NaiveDate;

use super::candidates::{days_apart, parse_day, truthy};
use crate::options::HeldMatch;
use crate::rows::Existing;

/// The words of a bank's text that name something: lowercase, no numbers, no single letters.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 1 && !word.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

/// Whether two bank texts name the same place: at least half the words of the shorter one are
/// in the other. A bank writes a hold and its booking alike, give or take a store number.
pub(crate) fn is_alike(one: Option<&str>, other: Option<&str>) -> bool {
    let (one, other) = (words(one.unwrap_or("")), words(other.unwrap_or("")));
    let (short, long) = if one.len() <= other.len() {
        (&one, &other)
    } else {
        (&other, &one)
    };
    let shared = short.iter().filter(|word| long.contains(word)).count();
    shared > 0 && shared * 2 >= short.len()
}

/// The largest difference the strategy accepts between a hold and its booking.
fn tolerance(strategy: &HeldMatch, amount: i64) -> u128 {
    u128::from(amount.unsigned_abs()) * u128::from(strategy.tolerance_bps) / 10_000
}

/// The hold an otherwise unmatched booked row settles: one this batch no longer reports, same
/// sign, within the days, and the same amount or alike text within the tolerance. Alike text
/// wins, then a live hold over a retired one (only then is a deleted row `held`, and the
/// caller revives it), then the closest amount and date.
pub(crate) fn find(
    strategy: &HeldMatch,
    existing: &[Existing],
    is_claimed: impl Fn(usize) -> bool,
    (date, amount): (NaiveDate, i64),
    text: Option<&str>,
) -> Option<usize> {
    let allowed = tolerance(strategy, amount);
    existing
        .iter()
        .enumerate()
        .filter(|(index, row)| {
            row.held
                && !is_claimed(*index)
                && !row.cleared
                && !row.reconciled
                && !row.is_parent
                && !row.is_child
                && amount != 0
                && row.amount.signum() == amount.signum()
        })
        .filter_map(|(index, row)| {
            let off = u128::from(row.amount.abs_diff(amount));
            let days = days_apart(date, parse_day(&row.date)?);
            let alike = is_alike(text, truthy(&row.imported_payee));
            let fits = off == 0 || (alike && off <= allowed);
            let key = (!alike, row.tombstone, off, days, index);
            (fits && days <= u64::from(strategy.days)).then_some(key)
        })
        .min()
        .map(|(.., index)| index)
}
