use std::collections::HashSet;

use chrono::{Days, NaiveDate};
use fgbudget_import::{BankRow, Existing};

use crate::Settings;

/// A bank transaction and a hand-entered one that may be the same purchase: close in amount
/// and date, but not close enough for any matching pass to merge them, or entered by hand
/// only after the bank's was imported. With `is_transfer`, a bank transaction and a row of
/// another account with the opposite amount, which may be the two halves of one transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearMiss {
    pub bank_transaction: String,
    pub entered_transaction: String,
    pub is_transfer: bool,
}

fn day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// The largest difference from a bank's amount that is still close: the configured share.
fn allowed(amount: i64, settings: &Settings) -> u64 {
    amount.unsigned_abs() / 100 * u64::from(settings.duplicate_percent)
        + amount.unsigned_abs() % 100 * u64::from(settings.duplicate_percent) / 100
}

/// An import bank sync did not make: it carries an id and none of the data a sync stores, as a
/// row from a bank's file imported in an Actual client does. Ids of two sources never match.
fn is_foreign(row: &Existing) -> bool {
    row.imported_id.is_some() && row.raw_synced_data.is_none()
}

/// The transaction closest to an added bank row that may be the same purchase, if any is
/// close: entered by hand or a hold the bank left behind, not matched by this import, the same
/// direction of money, within the configured share of the bank's amount and number of days.
/// Another source's import is close only at the very amount. Each one is offered once.
pub(crate) fn closest<'a>(
    amount: i64,
    date: &str,
    existing: &'a [Existing],
    taken: &HashSet<String>,
    settings: &Settings,
) -> Option<&'a Existing> {
    if settings.duplicate_percent == 0 || amount == 0 {
        return None;
    }
    let date = day(date)?;
    let allowed = allowed(amount, settings);
    existing
        .iter()
        .filter(|row| !row.tombstone && !row.is_child)
        .filter(|row| row.imported_id.is_none() || row.held || is_foreign(row))
        .filter(|row| !taken.contains(&row.id) && row.amount.signum() == amount.signum())
        .filter_map(|row| {
            let off = row.amount.abs_diff(amount);
            let days = (day(&row.date)? - date).num_days().unsigned_abs();
            // Two imports are told apart by their ids: only the very amount makes them one.
            let limit = if is_foreign(row) { 0 } else { allowed };
            let is_close = off <= limit && days <= u64::from(settings.duplicate_days);
            is_close.then_some((off, days, row))
        })
        .min_by(|a, b| (a.0, a.1, &a.2.id).cmp(&(b.0, b.1, &b.2.id)))
        .map(|(_, _, row)| row)
}

fn is_whole(row: &&Existing) -> bool {
    !row.tombstone && !row.is_child && row.amount != 0
}

/// Hand-entered transactions, entered after the import and since `duplicate_days` before the
/// bank's oldest row, that repeat an import within the configured amount share and days: no
/// matching pass saw the two together. Each pairs with the closest import, by amount then
/// days, and an import is offered once.
pub(crate) fn repeats(
    existing: &[Existing],
    taken: &HashSet<String>,
    rows: &[BankRow],
    settings: &Settings,
) -> Vec<NearMiss> {
    let days = u64::from(settings.duplicate_days);
    let oldest = rows
        .iter()
        .filter_map(|row| day(row.date.as_deref()?))
        .min();
    let since = oldest.and_then(|oldest| oldest.checked_sub_days(Days::new(days)));
    let Some(since) = since.filter(|_| settings.duplicate_percent > 0) else {
        return Vec::new();
    };
    let imported: Vec<(&Existing, NaiveDate)> = existing
        .iter()
        .filter(is_whole)
        .filter(|row| row.imported_id.is_some())
        .filter_map(|row| Some((row, day(&row.date)?)))
        .collect();
    let entered = existing
        .iter()
        .filter(is_whole)
        .filter(|row| row.imported_id.is_none() && !row.reconciled && !taken.contains(&row.id));
    let mut used: HashSet<String> = HashSet::new();
    let mut found = Vec::new();
    for row in entered {
        let Some(date) = day(&row.date).filter(|date| *date >= since) else {
            continue;
        };
        let apart = |other: NaiveDate| (other - date).num_days().unsigned_abs();
        let off = |bank: &Existing| bank.amount.abs_diff(row.amount);
        let is_close = |bank: &Existing| {
            bank.amount.signum() == row.amount.signum()
                && off(bank) <= allowed(bank.amount, settings)
        };
        let closest = imported
            .iter()
            .filter(|(bank, on)| is_close(bank) && apart(*on) <= days)
            .filter(|(bank, _)| !used.contains(&bank.id))
            .min_by_key(|(bank, on)| (off(bank), apart(*on), &bank.id));
        if let Some((bank, _)) = closest {
            used.insert(bank.id.clone());
            found.push(NearMiss {
                bank_transaction: bank.id.clone(),
                entered_transaction: row.id.clone(),
                is_transfer: false,
            });
        }
    }
    found
}
