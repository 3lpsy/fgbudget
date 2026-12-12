use std::time::Duration;

use fgbudget_import::ManualMatch;
use fgbudget_queries::MAX_BANK_REQUESTS_PER_DAY;
use fgbudget_simplefin::ProtocolVersion;
use fgbudget_writes::Tz;

/// How bank sync behaves. The defaults import what upstream Actual would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Import transactions the bank has not posted yet, as uncleared, as upstream Actual
    /// does. Off: only posted ones, whose id, amount and date no longer change.
    pub include_pending: bool,
    /// How many days before the last sync a sync asks for again. A bank posts a purchase days
    /// after it happened, and the bridge lists it later still, under the day it happened.
    pub overlap_days: u32,
    /// How far back a newly linked account starts when the link names no day.
    pub first_sync_days: u32,
    /// The longest span one sync asks for; an older start is moved up to it.
    pub max_span_days: u32,
    /// The most requests one connection sends the bridge in any 24 hours; SimpleFIN allows
    /// about 24. A read that would pass it is refused with the moment it fits again.
    pub max_daily_requests: u32,
    /// How long the bridge is given to list a connection's accounts for the linking screen,
    /// where a person waits: 1 to 60 seconds, far less than a sync is given.
    pub accounts_timeout: Duration,
    /// fgbudget's pass that pairs a bank row with a hand-entered one of a close amount.
    pub manual_match: ManualMatch,
    /// A bank row and an unmatched hand-entered one are reported as a possible duplicate when
    /// their amounts differ by at most this many percent of the bank's. 0 reports none.
    pub duplicate_percent: u32,
    /// And their dates by at most this many days.
    pub duplicate_days: u32,
    /// A bank row and a row of another account with exactly the opposite amount, at most
    /// this many days apart, are one transfer: linked when nothing else fits, else reported.
    pub transfer_days: u32,
    /// An account whose data at the bridge is more than this many days old is said to be
    /// behind, and is read further back until the bridge catches up. 0 never says so.
    pub stale_days: u32,
    pub protocol_version: Option<ProtocolVersion>,
    /// The zone "today" is taken in: the default sync start and each sync's date window.
    pub timezone: Tz,
    /// How long a bank's account list is served again without asking the bridge: long enough
    /// to open the linking sheet twice, short enough that a new account shows the same sitting.
    pub accounts_cache_secs: u32,
    /// The most connections one budget file holds.
    pub max_connections: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            include_pending: true,
            overlap_days: 10,
            first_sync_days: 90,
            max_span_days: 720,
            max_daily_requests: 20,
            accounts_timeout: Duration::from_secs(15),
            manual_match: ManualMatch::default(),
            duplicate_percent: 25,
            duplicate_days: 10,
            transfer_days: 5,
            stale_days: 3,
            protocol_version: None,
            timezone: Tz::UTC,
            accounts_cache_secs: 300,
            max_connections: 20,
        }
    }
}

impl Settings {
    pub(crate) fn ensure_valid(&self) -> Result<(), &'static str> {
        if self.overlap_days > 60 {
            return Err("bank sync overlap must be at most 60 days");
        }
        if !(1..=3650).contains(&self.first_sync_days) || !(1..=3650).contains(&self.max_span_days)
        {
            return Err("bank sync spans must be 1 to 3650 days");
        }
        if !(1..=MAX_BANK_REQUESTS_PER_DAY).contains(&self.max_daily_requests) {
            return Err("the daily request limit must be 1 to 1000");
        }
        if !(1..=60).contains(&self.accounts_timeout.as_secs()) {
            return Err("the accounts timeout must be 1 to 60 seconds");
        }
        if self.manual_match.days > 60
            || self.duplicate_days > 60
            || self.transfer_days > 60
            || self.stale_days > 60
        {
            return Err("bank sync match windows must be at most 60 days");
        }
        if self.manual_match.tolerance_bps > 10_000 || self.duplicate_percent > 100 {
            return Err("bank sync tolerances must be at most 100 percent");
        }
        if self.manual_match.tolerance_minor < 0 {
            return Err("bank sync tolerance must not be negative");
        }
        Ok(())
    }
}
