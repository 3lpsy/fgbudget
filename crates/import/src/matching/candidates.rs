use chrono::NaiveDate;

use super::order::sort_by_distance;
use crate::rows::Existing;

// How far the fuzzy pass looks on either side of the incoming date.
pub(crate) const WINDOW_DAYS: u64 = 7;

/// Reads a day in the one form upstream stores and compares.
pub(crate) fn parse_day(text: &str) -> Option<NaiveDate> {
    (text.len() == 10)
        .then(|| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok())
        .flatten()
}

/// Whole days between two dates. Upstream measures in local milliseconds, which orders the
/// same way except across a daylight-saving change.
pub(crate) fn days_apart(a: NaiveDate, b: NaiveDate) -> u64 {
    (a - b).num_days().unsigned_abs()
}

pub(crate) fn truthy(text: &Option<String>) -> Option<&str> {
    text.as_deref().filter(|text| !text.is_empty())
}

/// Upstream's first lookup: the first row carrying the imported id. A deleted row counts only
/// when deleted transactions are not imported again.
pub(crate) fn by_imported_id(
    existing: &[Existing],
    id: &str,
    reimport_deleted: bool,
) -> Option<usize> {
    existing.iter().position(|row| {
        row.imported_id.as_deref() == Some(id) && !(reimport_deleted && row.tombstone)
    })
}

/// Upstream's fuzzy dataset for one incoming transaction: live rows of the same amount within
/// the window, nearest date first, as indexes into `existing`.
pub(crate) fn fuzzy(
    existing: &[Existing],
    date: NaiveDate,
    amount: i64,
    imported_id: Option<&str>,
    strict_id_checking: bool,
) -> Vec<usize> {
    let mut found: Vec<(u64, usize)> = existing
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.tombstone && row.amount == amount)
        // With both ids set and no id match, the two are different transactions.
        .filter(|(_, row)| {
            !strict_id_checking || row.imported_id.is_none() || imported_id.is_none()
        })
        .filter_map(|(index, row)| Some((days_apart(date, parse_day(&row.date)?), index)))
        .filter(|(distance, _)| *distance <= WINDOW_DAYS)
        .collect();
    sort_by_distance(&mut found);
    found.into_iter().map(|(_, index)| index).collect()
}
