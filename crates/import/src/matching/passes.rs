use std::collections::HashSet;

use chrono::NaiveDate;
use fgbudget_rules::Slot;

use super::candidates::{by_imported_id, fuzzy, parse_day, truthy};
use super::{held, manual};
use crate::error::ImportError;
use crate::options::Options;
use crate::rows::{Existing, Prepared};

/// How an incoming row was paired with an existing transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    ImportedId,
    /// Same amount, near date, same payee.
    Payee,
    /// Same amount, near date, any payee.
    Amount,
    /// fgbudget's optional pass. Never produced with default options.
    Manual,
    /// fgbudget's optional pass: a hold booked under another id. Never produced with default
    /// options.
    Held,
}

pub(super) struct Step {
    pub(super) date: NaiveDate,
    pub(super) amount: i64,
    pub(super) found: Option<(usize, MatchKind)>,
    pub(super) candidates: Vec<usize>,
    pub(super) transfer_matches: bool,
}

/// JavaScript's `===` between the incoming payee and a stored one: a missing payee equals
/// nothing, a null one equals a null one.
fn is_same_payee(incoming: &Slot<String>, row: &Existing) -> bool {
    match incoming {
        Slot::Absent => false,
        Slot::Null => row.payee.is_none(),
        Slot::Value(id) => row.payee.as_deref() == Some(id.as_str()),
    }
}

/// Upstream's `matchTransactions` after rules have run: for each row, the index of the
/// existing transaction it pairs with. Each pass runs over the whole batch before the next,
/// so a better match anywhere in the batch wins over a worse one earlier in it.
pub(crate) fn match_rows(
    rows: &[Prepared],
    existing: &[Existing],
    options: &Options,
) -> Result<Vec<Option<(usize, MatchKind)>>, ImportError> {
    let mut claimed: HashSet<usize> = HashSet::new();
    let mut steps = Vec::with_capacity(rows.len());
    for row in rows {
        let text = row
            .transaction
            .date
            .value()
            .map(String::as_str)
            .unwrap_or_default();
        let bad = || ImportError::BadDate {
            row: row.source,
            date: text.to_owned(),
        };
        let date = parse_day(text).ok_or_else(bad)?;
        let amount = row.transaction.amount.value().copied().unwrap_or(0);
        let id = truthy(&row.imported_id);
        let found = id.and_then(|id| by_imported_id(existing, id, options.reimport_deleted));
        let candidates = match found {
            Some(index) => {
                claimed.insert(index);
                Vec::new()
            }
            None => fuzzy(existing, date, amount, id, options.strict_id_checking),
        };
        let found = found.map(|index| (index, MatchKind::ImportedId));
        steps.push(Step {
            date,
            amount,
            found,
            candidates,
            transfer_matches: false,
        });
    }

    if let Some(days) = options.transfer_days {
        super::transfers::match_peers(&mut steps, rows, existing, &mut claimed, days);
    }
    for kind in [MatchKind::Payee, MatchKind::Amount] {
        for (step, row) in steps
            .iter_mut()
            .zip(rows)
            .filter(|(step, _)| step.found.is_none() && !step.transfer_matches)
        {
            let wanted = |index: &&usize| {
                !claimed.contains(*index)
                    && (kind == MatchKind::Amount
                        || is_same_payee(&row.transaction.payee, &existing[**index]))
            };
            let found = step.candidates.iter().find(wanted).copied();
            if let Some(index) = found {
                claimed.insert(index);
                step.found = Some((index, kind));
            }
        }
    }

    if let Some(strategy) = &options.manual_match {
        for (step, row) in steps.iter_mut().zip(rows) {
            if step.found.is_some() || row.force_add || step.transfer_matches {
                continue;
            }
            let found = manual::find(
                strategy,
                existing,
                |index| {
                    claimed.contains(&index)
                        || (options.transfer_days.is_some() && existing[index].is_transfer)
                },
                step.date,
                step.amount,
                |candidate| is_same_payee(&row.transaction.payee, candidate),
            );
            if let Some(index) = found {
                claimed.insert(index);
                step.found = Some((index, MatchKind::Manual));
            }
        }
    }
    if let Some(strategy) = &options.held_match {
        for (step, row) in steps.iter_mut().zip(rows) {
            let is_booked = row.transaction.cleared.value() == Some(&true);
            if step.found.is_some() || row.force_add || step.transfer_matches || !is_booked {
                continue;
            }
            let text = row.transaction.imported_payee.value().map(String::as_str);
            let is_claimed = |index: usize| claimed.contains(&index);
            let found = held::find(
                strategy,
                existing,
                is_claimed,
                (step.date, step.amount),
                text,
            );
            if let Some(index) = found {
                claimed.insert(index);
                step.found = Some((index, MatchKind::Held));
            }
        }
    }
    Ok(steps.into_iter().map(|step| step.found).collect())
}
