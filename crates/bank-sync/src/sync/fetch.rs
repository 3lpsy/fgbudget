use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::{AccessUrl, AccountSet, AccountsQuery, DateRange, SimplefinError};
use fgbudget_writes::local_day;

use super::fresh::is_stale;
use super::summary::SyncState;
use crate::requests::{AskError, Share};
use crate::{BankSync, Settings};

/// The bridge's limit on account filters in one request.
const MAX_ACCOUNT_FILTERS: usize = 50;

pub(crate) fn link_start(link: &bank_account_link::Model) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&link.sync_start, "%Y-%m-%d").ok()
}

/// How far before its last sync a link asks while its account is off from the bank's balance.
/// The bridge has been seen to list a row days after it posted and to file it under the day
/// of the purchase, not the posting, so the overlap alone can pass it by for good.
pub(crate) const CATCH_UP_DAYS: u32 = 30;

/// The first day a link asks for: its start, or once it has synced, the overlap before that
/// sync, or the longer catch-up while its account is `behind` the bank's balance or the
/// bridge's data was stale. The overlap counts from the older of the sync and the bridge's
/// balance date: a bridge that stopped refreshing lists the missed days only when it resumes.
fn first_day(
    link: &bank_account_link::Model,
    settings: &Settings,
    is_behind: bool,
    hold: Option<NaiveDate>,
) -> Option<NaiveDate> {
    let start = link_start(link)?;
    let days = if is_behind || is_stale(link, settings) {
        settings.overlap_days.max(CATCH_UP_DAYS)
    } else {
        settings.overlap_days
    };
    let known = link
        .last_balance_at
        .map(|at| link.balance_date.map_or(at, |date| date.min(at)));
    let back = |days: u32| {
        let day = known.map(|at| local_day(settings.timezone, at))?;
        day.checked_sub_days(Days::new(u64::from(days)))
    };
    // The day before the oldest hold is asked for too, as far back as a catch-up reads: a
    // hold missing from the answer was then asked for, and may be retired.
    let held = hold.and_then(|day| Some(day.pred_opt()?.max(back(days.max(CATCH_UP_DAYS))?)));
    let again = back(days).map(|again| held.map_or(again, |held| held.min(again)));
    Some(again.map_or(start, |again| again.max(start)))
}

/// The span one sync asks for: the earliest day any link needs, at most `max_span_days` back,
/// to the end of tomorrow (the bank's day may be ahead), each bound the zone's day at UTC
/// midnight. `behind` are the accounts off from their bank's balance, `holds` the day of each
/// one's oldest hold.
pub(crate) fn range(
    links: &[bank_account_link::Model],
    (behind, holds): (&HashSet<String>, &HashMap<String, NaiveDate>),
    settings: &Settings,
    at: DateTime<Utc>,
) -> Option<DateRange> {
    let today = local_day(settings.timezone, at);
    let floor = today.checked_sub_days(Days::new(u64::from(settings.max_span_days)))?;
    let first = links
        .iter()
        .filter_map(|link| {
            let account = &link.account_id;
            let hold = holds.get(account).copied();
            first_day(link, settings, behind.contains(account), hold)
        })
        .min()?;
    let start = first.max(floor).min(today);
    let end = today.checked_add_days(Days::new(2))?;
    let seconds = |day: NaiveDate| day.and_time(NaiveTime::MIN).and_utc().timestamp();
    DateRange::new(seconds(start), seconds(end)).ok()
}

/// What a failed fetch leaves on the connection: who must act, and words for them.
pub(crate) fn failure(error: &SimplefinError) -> (SyncState, String) {
    match error {
        SimplefinError::AccessRefused => (
            SyncState::NeedsReconnect,
            "The bank bridge no longer accepts this connection. Link the bank again.".to_owned(),
        ),
        SimplefinError::PaymentRequired => (
            SyncState::NeedsReconnect,
            "The bank bridge wants its subscription renewed before it answers.".to_owned(),
        ),
        other => (SyncState::Failed, other.to_string()),
    }
}

impl BankSync {
    /// The read one sync makes of the bridge.
    pub(crate) fn sync_query(
        &self,
        links: &[bank_account_link::Model],
        range: DateRange,
    ) -> Result<AccountsQuery, SimplefinError> {
        let mut query =
            AccountsQuery::transactions(range).with_pending(self.settings.include_pending);
        if let Some(version) = self.settings.protocol_version {
            query = query.with_version(version);
        }
        if links.len() <= MAX_ACCOUNT_FILTERS {
            query = query.with_accounts(links.iter().map(|link| link.external_id.as_str()))?;
        }
        Ok(query)
    }

    pub(crate) async fn fetch(
        &self,
        connection_id: &str,
        access: &AccessUrl,
        links: &[bank_account_link::Model],
        range: DateRange,
        at: DateTime<Utc>,
    ) -> Result<AccountSet, AskError> {
        let query = self.sync_query(links, range)?;
        self.ask(connection_id, access, &query, Share::Whole, None, at)
            .await
    }
}
