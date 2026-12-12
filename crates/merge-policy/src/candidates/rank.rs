use chrono::NaiveDate;
use fgbudget_changes::StoredTransaction;

use crate::leg::is_bank;

/// How far apart two rows may be and still be offered as one purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The largest difference in amount, as a percent of the larger of the two. 0 is exact.
    pub tolerance_percent: u32,
    /// The largest difference in days.
    pub window_days: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            tolerance_percent: 20,
            window_days: 5,
        }
    }
}

/// One row that may be the same purchase as the row asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    /// 1 to 100: how likely the two are one purchase. The list is ordered by it.
    pub score: u8,
    /// Minor units between the two amounts.
    pub amount_off: u64,
    pub days_apart: u32,
}

pub(crate) fn day(date: Option<i64>) -> Option<NaiveDate> {
    let date = date?;
    let year = i32::try_from(date / 10_000).ok()?;
    let month = u32::try_from(date / 100 % 100).ok()?;
    NaiveDate::from_ymd_opt(year, month, u32::try_from(date % 100).ok()?)
}

pub(crate) fn allowed(a: i64, b: i64, percent: u32) -> u64 {
    let larger = u128::from(a.unsigned_abs().max(b.unsigned_abs()));
    u64::try_from(larger * u128::from(percent) / 100).unwrap_or(u64::MAX)
}

pub(crate) fn is_whole(row: &StoredTransaction) -> bool {
    !row.tombstone && !row.is_child && !row.reconciled && !row.starting_balance_flag
}

fn score(
    target: &StoredTransaction,
    row: &StoredTransaction,
    off: u64,
    days: u32,
    limits: &Limits,
) -> u8 {
    let allowed = allowed(target.amount, row.amount, limits.tolerance_percent).max(1);
    let window = u64::from(limits.window_days.max(1));
    let mut lost = (u128::from(off) * 40 / u128::from(allowed)).min(40) as u64;
    lost += (u64::from(days) * 30 / window).min(30);
    // One from a bank and one from a person is the everyday duplicate.
    if is_bank(target) == is_bank(row) {
        lost += 15;
    }
    let differs = target.payee.is_some() && row.payee.is_some() && target.payee != row.payee;
    if differs {
        lost += 10;
    }
    u8::try_from(100_u64.saturating_sub(lost).max(1)).unwrap_or(1)
}

/// The rows of `rows` that may be the same purchase as `target`, likeliest first: a whole,
/// unlocked row on the same side of zero, within the limits, that no person said is another
/// purchase. Two booked bank rows are two purchases and are never offered for each other.
pub fn rank(
    target: &StoredTransaction,
    rows: &[StoredTransaction],
    is_distinct: impl Fn(&str, &str) -> bool,
    limits: &Limits,
) -> Vec<Candidate> {
    let Some(date) = day(target.date).filter(|_| is_whole(target) && target.amount != 0) else {
        return Vec::new();
    };
    let mut found: Vec<Candidate> = rows
        .iter()
        .filter(|row| row.id != target.id && is_whole(row))
        .filter(|row| row.amount.signum() == target.amount.signum())
        .filter(|row| target.transfer_id.as_deref() != Some(row.id.as_str()))
        .filter(|row| !(is_bank(row) && is_bank(target) && row.cleared && target.cleared))
        .filter(|row| !is_distinct(&target.id, &row.id))
        .filter_map(|row| {
            let off = row.amount.abs_diff(target.amount);
            let days = (day(row.date)? - date).num_days().unsigned_abs();
            let days = u32::try_from(days).ok()?;
            let is_close = off <= allowed(target.amount, row.amount, limits.tolerance_percent)
                && days <= limits.window_days;
            is_close.then(|| Candidate {
                id: row.id.clone(),
                score: score(target, row, off, days, limits),
                amount_off: off,
                days_apart: days,
            })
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

/// The first and last day, `YYYYMMDD`, within `days` of a stored day; none for a day that is
/// not one.
pub fn window(date: i64, days: u32) -> Option<(i64, i64)> {
    let middle = day(Some(date))?;
    let span = chrono::Days::new(u64::from(days));
    let stored = |day: NaiveDate| day.format("%Y%m%d").to_string().parse::<i64>().ok();
    Some((
        stored(middle.checked_sub_days(span)?)?,
        stored(middle.checked_add_days(span)?)?,
    ))
}
