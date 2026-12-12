//! What one read of the bridge returned, as log lines: ids, dates and counts, never a row.

use chrono::DateTime;
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::{Account, AccountSet, AccountsQuery};

pub use fgbudget_bank_sync_api::Returned;

const MAX_MESSAGES: usize = 5;
const MAX_MESSAGE_CHARS: usize = 200;

/// Which read of the bridge a line is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Read {
    Sync,
    SyncRange,
    ExportRange,
}

impl Read {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Sync => "sync",
            Self::SyncRange => "sync_range",
            Self::ExportRange => "export_range",
        }
    }
}

/// What the answer holds for one link: none of it when it left the account out.
fn returned_of(link: &bank_account_link::Model, account: Option<&Account>) -> Returned {
    let mut returned = Returned {
        account_id: link.account_id.clone(),
        is_reported: account.is_some(),
        posted: 0,
        pending: 0,
        oldest: None,
        newest: None,
        balance_day: account
            .filter(|account| account.balance_date > 0)
            .and_then(|account| DateTime::from_timestamp(account.balance_date, 0))
            .map(|time| time.date_naive()),
    };
    for row in account.iter().flat_map(|account| &account.transactions) {
        if row.is_pending() {
            returned.pending += 1;
            continue;
        }
        returned.posted += 1;
        let day = DateTime::from_timestamp(row.posted, 0).map(|time| time.date_naive());
        returned.oldest = returned.oldest.min(day).or(day);
        returned.newest = returned.newest.max(day);
    }
    returned
}

/// `id:posted/pending/oldest..newest@balance-day`, or `id:-` for an account the bridge left
/// out.
fn words(returned: &Returned) -> String {
    if !returned.is_reported {
        return format!("{}:-", returned.account_id);
    }
    let days = match (returned.oldest, returned.newest) {
        (Some(oldest), Some(newest)) => format!("/{oldest}..{newest}"),
        _ => String::new(),
    };
    let fresh = returned.balance_day.map(|day| format!("@{day}"));
    let fresh = fresh.unwrap_or_default();
    format!(
        "{}:{}/{}{days}{fresh}",
        returned.account_id, returned.posted, returned.pending
    )
}

/// Each link beside what the answer holds for it, in the links' order.
pub(crate) fn returned(links: &[bank_account_link::Model], set: &AccountSet) -> Vec<Returned> {
    let of = |link: &bank_account_link::Model| {
        let account = set.accounts.iter().find(|one| one.id == link.external_id);
        returned_of(link, account)
    };
    links.iter().map(of).collect()
}

fn day(seconds: i64) -> String {
    DateTime::from_timestamp(seconds, 0)
        .map(|time| time.date_naive().to_string())
        .unwrap_or_default()
}

/// The line one answered read leaves, and a second one when the bridge sent errors. The
/// bridge's words are its own about the connection, already cleaned for display.
pub(crate) fn log_read(
    read: Read,
    connection_id: &str,
    query: &AccountsQuery,
    links: &[bank_account_link::Model],
    set: &AccountSet,
) {
    let rows = returned(links, set);
    let (start_ts, end_ts) = match query.range() {
        Some(range) => (range.start(), range.end()),
        None => (0, 0),
    };
    let per_linked: Vec<String> = rows.iter().map(words).collect();
    let upstream_codes = set.codes().join(" ");
    tracing::info!(
        read = read.as_str(),
        connection_id,
        protocol = query.version_words(),
        range_from = %day(start_ts),
        range_until = %day(end_ts),
        start_ts,
        end_ts,
        pending_asked = query.is_pending_included(),
        accounts_asked = query.account_count(),
        accounts_returned = set.accounts.len(),
        rows_posted = rows.iter().map(|one| one.posted).sum::<u32>(),
        rows_pending = rows.iter().map(|one| one.pending).sum::<u32>(),
        returned = %per_linked.join(" "),
        upstream_codes,
        "bank bridge answered"
    );
    let notices = set.notices();
    if notices.is_empty() {
        return;
    }
    let said: Vec<String> = notices
        .iter()
        .take(MAX_MESSAGES)
        .map(|notice| notice.message.chars().take(MAX_MESSAGE_CHARS).collect())
        .collect();
    tracing::warn!(
        read = read.as_str(),
        connection_id,
        upstream_codes,
        bridge_errors = notices.len(),
        bridge_messages = %said.join(" | "),
        "the bank bridge reported errors"
    );
}
