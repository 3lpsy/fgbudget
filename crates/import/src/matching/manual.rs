use chrono::NaiveDate;

use super::candidates::{days_apart, parse_day};
use crate::options::ManualMatch;
use crate::rows::Existing;

/// The largest difference the strategy accepts for a bank amount.
fn tolerance(strategy: &ManualMatch, amount: i64) -> u128 {
    let share = u128::from(amount.unsigned_abs()) * u128::from(strategy.tolerance_bps) / 10_000;
    share.max(u128::from(strategy.tolerance_minor.unsigned_abs()))
}

/// fgbudget's own pass: the best unclaimed hand-entered transaction for a bank row. Only a
/// whole, unlocked transaction without an imported id qualifies, on the same side of zero.
/// Same payee wins, then the closest amount, then the closest date, then the given order.
pub(crate) fn find(
    strategy: &ManualMatch,
    existing: &[Existing],
    is_claimed: impl Fn(usize) -> bool,
    date: NaiveDate,
    amount: i64,
    is_same_payee: impl Fn(&Existing) -> bool,
) -> Option<usize> {
    let allowed = tolerance(strategy, amount);
    existing
        .iter()
        .enumerate()
        .filter(|(index, row)| {
            !is_claimed(*index)
                && !row.tombstone
                && !row.reconciled
                && !row.is_parent
                && !row.is_child
                && row.imported_id.is_none()
                && amount != 0
                && row.amount.signum() == amount.signum()
        })
        .filter_map(|(index, row)| {
            let off = u128::from(row.amount.abs_diff(amount));
            let days = days_apart(date, parse_day(&row.date)?);
            (off <= allowed && days <= u64::from(strategy.days)).then_some((
                !is_same_payee(row),
                off,
                days,
                index,
            ))
        })
        .min()
        .map(|(.., index)| index)
}
