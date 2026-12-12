//! How much of a connection's day of requests to its bank is left, said before a sync would
//! use the last of them.
use fgbudget_webui_model::{BankConnection, SyncState};

use crate::wait::wait_length;

/// At or under this many left, the page warns before a sync uses them up.
pub(crate) const NEARLY_SPENT: u32 = 3;

fn requests(count: u32) -> &'static str {
    if count == 1 { "request" } else { "requests" }
}

/// How long until the oldest request leaves the day, as said after "in".
fn comes_back(connection: &BankConnection, now: i64) -> Option<String> {
    let at = connection.request_frees_at.filter(|at| *at > now)?;
    Some(wait_length(u32::try_from(at - now).ok()))
}

/// The requests a connection has left, unless it waits for a new sign-in and asks nothing.
fn left_of(connection: &BankConnection) -> Option<u32> {
    if connection.state == SyncState::NeedsReconnect {
        return None;
    }
    connection.requests_left()
}

/// The line under a connection: how many of today's requests are left and, once few are,
/// when the next comes back. The flag marks a day nearly spent.
pub(crate) fn requests_line(connection: &BankConnection, now: i64) -> Option<(String, bool)> {
    let left = left_of(connection)?;
    let limit = connection.requests_limit;
    let back = comes_back(connection, now);
    let line = match (left, back) {
        (0, Some(back)) => format!("No bank requests left today. One comes back in {back}"),
        (0, None) => "No bank requests left today".to_owned(),
        (left, Some(back)) if left <= NEARLY_SPENT => {
            format!("{left} of {limit} bank requests left today. One more in {back}")
        }
        (left, _) => format!("{left} of {limit} bank requests left today"),
    };
    Some((line, left <= NEARLY_SPENT))
}

/// What the line under "Sync now" says while nothing else is to be said: the connection
/// closest to its limit, once it is nearly there. Named when the budget has several.
pub(crate) fn nearly_spent_words(connections: &[BankConnection], now: i64) -> Option<String> {
    let (connection, left) = connections
        .iter()
        .filter_map(|connection| Some((connection, left_of(connection)?)))
        .filter(|(_, left)| *left <= NEARLY_SPENT)
        .min_by_key(|(_, left)| *left)?;
    let named = match connections.len() {
        1 => String::new(),
        _ => format!(" for {}", connection.institution),
    };
    Some(match (left, comes_back(connection, now)) {
        (0, Some(back)) => format!("No bank requests left today{named}. More in {back}."),
        (0, None) => format!("No bank requests left today{named}."),
        (left, _) => format!("Only {left} bank {} left today{named}.", requests(left)),
    })
}
