use std::collections::HashSet;

use chrono::{DateTime, Days, NaiveDate, Utc};
use fgbudget_actual_queries::{ChargeRow, MAX_CHARGE_HISTORY, charge_history, stored_schedules};
use fgbudget_actual_schedules::{Amount, Recurs, Terms, When};
use fgbudget_changes::new_id;
use fgbudget_queries::{FoundSeries, decided_recurring_fingerprints, keep_recurring_suggestions};
use fgbudget_recurring_detect::{Cadence, Charge, Series, detect_where};
use sea_orm::ConnectionTrait;

use crate::cadence::cadence_of;
use crate::load::{date_of, day_of};
use crate::{RecurringError, RecurringSettings};

/// What one detection pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanOutcome {
    /// Transactions read.
    pub read: usize,
    /// Series kept as suggestions: none a schedule covers or a person decided, at most the limit.
    pub found: usize,
    /// Of those, suggestions that were not known before.
    pub new: u64,
}

/// What a schedule already tracks. The amount keeps two subscriptions at one payee apart.
struct Covered {
    payee: Option<String>,
    account: Option<String>,
    cadence: Option<Cadence>,
    amount: Option<Amount>,
}

fn covered(conditions: &str) -> Option<Covered> {
    let terms = Terms::read(conditions).ok()?;
    let cadence = match &terms.when {
        Some(When::Recurs(config)) => Recurs::of(config).as_ref().and_then(cadence_of),
        // A one-time reminder tracks one day, never a series.
        _ => return None,
    };
    Some(Covered {
        payee: terms.payee,
        account: terms.account,
        cadence,
        amount: terms.amount,
    })
}

fn is_covered(series: &Series, tracked: &[Covered]) -> bool {
    tracked.iter().any(|tracked| {
        tracked.payee.as_deref() == Some(series.payee.as_str())
            && tracked
                .account
                .as_deref()
                .is_none_or(|id| id == series.account)
            && tracked
                .cadence
                .is_none_or(|cadence| cadence == series.cadence)
            && tracked
                .amount
                .is_none_or(|amount| amount.is_match(series.typical))
    })
}

/// One detection pass over a budget's history: two statements on the budget, then the found
/// series are kept as open suggestions. Nothing in the budget changes.
pub async fn scan<S: ConnectionTrait, B: ConnectionTrait>(
    server: &S,
    budget: &B,
    file_id: &str,
    (today, now): (NaiveDate, DateTime<Utc>),
    settings: &RecurringSettings,
) -> Result<ScanOutcome, RecurringError> {
    let since = today
        .checked_sub_days(Days::new(u64::from(settings.history_days)))
        .unwrap_or(today);
    let rows = charge_history(budget, date_of(since)?, MAX_CHARGE_HISTORY).await?;
    let read = rows.len();
    let schedules = stored_schedules(budget).await?;
    // A charge linked to a live schedule belongs to that item; a deleted one frees it.
    let is_tracked = |row: &ChargeRow| {
        let linked = row.schedule.as_deref();
        linked.is_some_and(|id| schedules.iter().any(|schedule| schedule.id == id))
    };
    let charges: Vec<Charge> = rows
        .into_iter()
        .filter(|row| !is_tracked(row))
        .filter_map(|row| {
            Some(Charge {
                id: row.id,
                date: day_of(row.date)?,
                amount: row.amount,
                payee: row.payee?,
                account: row.account?,
            })
        })
        .collect();
    let tracked: Vec<Covered> = schedules
        .iter()
        .filter_map(|schedule| covered(&schedule.conditions))
        .collect();
    let decided: HashSet<String> = decided_recurring_fingerprints(server, file_id)
        .await?
        .into_iter()
        .collect();
    let series = detect_where(&charges, today, &settings.detection(), |series| {
        !is_covered(series, &tracked) && !decided.contains(&series.fingerprint())
    });
    let found: Vec<FoundSeries> = series
        .iter()
        .filter_map(|series| {
            Some(FoundSeries {
                id: new_id(),
                fingerprint: series.fingerprint(),
                confidence: series.confidence.min(100),
                payload: serde_json::to_string(series).ok()?,
            })
        })
        .collect();
    let new = keep_recurring_suggestions(server, file_id, &found, now).await?;
    Ok(ScanOutcome {
        read,
        found: found.len(),
        new,
    })
}
