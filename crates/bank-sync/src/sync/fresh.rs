//! How fresh the bridge's copy of a bank's data is. A bridge can stop refreshing one
//! institution for days while its connection answers as usual, then list everything at once.

use chrono::{DateTime, Duration, Utc};
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::{Account, AccountSet};

use crate::Settings;

/// The bridge's date for an account's balance, when it is a usable one: a bridge's clock may
/// run a little ahead, and a date of zero or far in the future says nothing.
pub(crate) fn balance_date(account: &Account, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let date = DateTime::from_timestamp(account.balance_date, 0)?;
    (account.balance_date > 0 && date <= at + Duration::days(1)).then_some(date)
}

/// Whether data dated `date` is behind at `at`: older than the configured days. 0 never is.
pub(crate) fn is_behind(date: DateTime<Utc>, at: DateTime<Utc>, settings: &Settings) -> bool {
    settings.stale_days > 0 && at - date > Duration::days(i64::from(settings.stale_days))
}

/// Whether the bridge's data for a link was behind when the link last synced.
pub(crate) fn is_stale(link: &bank_account_link::Model, settings: &Settings) -> bool {
    match (link.balance_date, link.last_balance_at) {
        (Some(date), Some(at)) => is_behind(date, at, settings),
        _ => false,
    }
}

/// The budget accounts whose data at the bridge is behind in this answer.
pub(crate) fn feeds_behind(
    links: &[bank_account_link::Model],
    set: &AccountSet,
    settings: &Settings,
    at: DateTime<Utc>,
) -> Vec<String> {
    let is_late = |link: &&bank_account_link::Model| {
        let account = set.accounts.iter().find(|one| one.id == link.external_id);
        let date = account.and_then(|account| balance_date(account, at));
        date.is_some_and(|date| is_behind(date, at, settings))
    };
    let late = links.iter().filter(is_late);
    late.map(|link| link.account_id.clone()).collect()
}
