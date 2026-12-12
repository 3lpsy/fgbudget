//! Holds: rows imported while the bank had not booked them. A hold the bank stops reporting
//! was booked under another id, which the import settles, or dropped, which is retired here:
//! deleted and marked, so the same id reported again brings the row back.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Days, NaiveDate, Utc};
use fgbudget_actual_queries::import_rows;
use fgbudget_import::Existing;
use fgbudget_orm::bank_account_link;
use fgbudget_writes::{live_file, millis_of, naive_day};
use serde_json::Value;

use crate::{BankSync, BankSyncError};

/// How old a hold must be before its absence from an answer retires it. A bank books or
/// drops a hold within days, and a booking can be listed days after the hold has gone.
pub(crate) const DROPPED_AFTER_DAYS: u64 = 7;

fn raw(text: Option<&str>) -> Option<Value> {
    serde_json::from_str(text?).ok()
}

/// Whether a row was imported pending and has not been settled, cleared or locked since.
pub(crate) fn is_held(cleared: bool, raw_synced_data: Option<&str>) -> bool {
    !cleared && raw(raw_synced_data).is_some_and(|raw| raw["pending"] == true)
}

/// Whether raw data carries the mark of a hold this module retired.
pub(crate) fn is_retired(raw_synced_data: Option<&str>) -> bool {
    raw(raw_synced_data).is_some_and(|raw| raw["dropped"] == true)
}

/// Whether a deleted row is a hold this module retired, not one a person deleted.
pub(crate) fn is_dropped(row: &Existing) -> bool {
    row.tombstone && is_retired(row.raw_synced_data.as_deref())
}

/// A hold to retire, with the raw data that marks it as dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Retired {
    pub id: String,
    pub raw_synced_data: String,
}

/// What an answer covered for one bank account: its id at the bridge and the first day asked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Covered<'a> {
    pub external_id: &'a str,
    pub from: NaiveDate,
}

/// The holds of this bank account an answer no longer reports and no booked row settled:
/// plain, uncleared, inside the days the answer covered and older than the safe age.
pub(crate) fn dropped(
    existing: &[Existing],
    taken: &HashSet<String>,
    covered: Covered<'_>,
    today: NaiveDate,
) -> Vec<Retired> {
    let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
    let is_plain = |row: &&Existing| {
        row.held && !row.tombstone && !row.reconciled && !row.is_parent && !row.is_child
    };
    let rows = existing.iter().filter(is_plain);
    let rows = rows.filter(|row| !row.is_transfer && !taken.contains(&row.id));
    rows.filter_map(|row| {
        let mut raw = raw(row.raw_synced_data.as_deref())?;
        let date = day(&row.date)?;
        let is_old = date.checked_add_days(Days::new(DROPPED_AFTER_DAYS))? <= today;
        let is_own = raw["account"] == covered.external_id;
        if !(is_old && is_own && date > covered.from) {
            return None;
        }
        raw["dropped"] = Value::Bool(true);
        Some(Retired {
            id: row.id.clone(),
            raw_synced_data: raw.to_string(),
        })
    })
    .collect()
}

impl BankSync {
    /// The day of the oldest hold in each linked budget account that has one. A sync asks
    /// back to it, so that a hold missing from the answer was asked for.
    pub(crate) async fn oldest_holds(
        &self,
        file_id: &str,
        links: &[bank_account_link::Model],
        at: DateTime<Utc>,
    ) -> Result<HashMap<String, NaiveDate>, BankSyncError> {
        let mut oldest = HashMap::new();
        if !self.settings.include_pending {
            return Ok(oldest);
        }
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut lease = self.budgets.lock(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        for link in links {
            let rows = import_rows(budget.db(), &link.account_id).await?;
            let held = rows.iter().filter(|row| {
                !row.tombstone && is_held(row.cleared, row.raw_synced_data.as_deref())
            });
            if let Some(day) = held.filter_map(|row| naive_day(row.date)).min() {
                oldest.insert(link.account_id.clone(), day);
            }
        }
        Ok(oldest)
    }
}
