use fgbudget_changes::StoredTransaction;

use super::rank::{Candidate, Limits, allowed, day, is_whole};
use super::words::is_transfer_text;

/// What a twin loses when nothing but its amount and day says it is a transfer.
const UNLIKELY: u64 = 25;

/// Whether a row can become one half of a transfer: whole, unlocked, in an account, neither
/// split nor a transfer already, and moving money.
pub fn is_plain(row: &StoredTransaction) -> bool {
    is_whole(row)
        && !row.is_parent
        && row.transfer_id.is_none()
        && row.account.is_some()
        && row.amount != 0
}

/// How far two rows are from being one transfer's two halves, as `(minor units between the
/// magnitudes, days)`; none when they are on the same side of zero or carry no day.
pub(crate) fn closeness(a: &StoredTransaction, b: &StoredTransaction) -> Option<(u64, u32)> {
    if a.amount.signum() * b.amount.signum() >= 0 {
        return None;
    }
    let off = a.amount.unsigned_abs().abs_diff(b.amount.unsigned_abs());
    let days = (day(a.date)? - day(b.date)?).num_days().unsigned_abs();
    Some((off, u32::try_from(days).ok()?))
}

fn lost(
    target: &StoredTransaction,
    row: &StoredTransaction,
    off: u64,
    days: u32,
    limits: &Limits,
) -> u64 {
    let allowed = allowed(target.amount, row.amount, limits.tolerance_percent).max(1);
    let window = u64::from(limits.window_days.max(1));
    let amount = (u128::from(off) * 40 / u128::from(allowed)).min(40) as u64;
    amount + (u64::from(days) * 30 / window).min(30)
}

/// Rows that may be `target`'s transfer half, likeliest first: plain, another account, the
/// other sign, within the limits, not called different by a person. A twin scores high only
/// when the target has no category, `text` (its payee and bank text) reads like a payment or
/// transfer, and it is the only twin.
pub fn twins(
    target: &StoredTransaction,
    rows: &[StoredTransaction],
    is_distinct: impl Fn(&str, &str) -> bool,
    limits: &Limits,
    text: &str,
) -> Vec<Candidate> {
    if !is_plain(target) {
        return Vec::new();
    }
    let found: Vec<(u64, Candidate)> = rows
        .iter()
        .filter(|row| row.id != target.id && is_plain(row) && row.account != target.account)
        .filter(|row| !is_distinct(&target.id, &row.id))
        .filter_map(|row| {
            let (off, days) = closeness(target, row)?;
            let is_close = off <= allowed(target.amount, row.amount, limits.tolerance_percent)
                && days <= limits.window_days;
            is_close.then(|| {
                let candidate = Candidate {
                    id: row.id.clone(),
                    score: 1,
                    amount_off: off,
                    days_apart: days,
                };
                (lost(target, row, off, days, limits), candidate)
            })
        })
        .collect();
    let is_likely = found.len() == 1 && target.category.is_none() && is_transfer_text(text);
    let unlikely = if is_likely { 0 } else { UNLIKELY };
    let mut found: Vec<Candidate> = found
        .into_iter()
        .map(|(lost, candidate)| Candidate {
            score: u8::try_from(100_u64.saturating_sub(lost + unlikely).max(1)).unwrap_or(1),
            ..candidate
        })
        .collect();
    found.sort_by(|a, b| {
        (b.score, a.days_apart, a.amount_off, &a.id).cmp(&(
            a.score,
            b.days_apart,
            b.amount_off,
            &b.id,
        ))
    });
    found
}
