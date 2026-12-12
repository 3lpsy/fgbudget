//! The line under "Sync now": it follows what the banks are doing, never what was pressed.
use fgbudget_webui_model::{BankConnection, SyncRequest, SyncRequestState, SyncState, ago};

use crate::requests::nearly_spent_words;
use crate::wait::sync_wait_words;

/// What a press of "Sync now" led to, kept while the page is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Pressed; the server has not answered yet.
    Sent,
    /// A sync runs. `before` is the newest sync known when it was asked for.
    Began { before: Option<i64> },
    /// Nothing began; the banks can be asked again after this many seconds.
    Waits(Option<u32>),
    /// The server refused the press: the line reads as if nothing was asked.
    Refused,
}

impl Asked {
    /// What the server's answer makes of the press.
    pub(crate) fn answered(request: SyncRequest, before: Option<i64>) -> Self {
        match request.state {
            SyncRequestState::Waiting => Self::Waits(request.retry_after_secs),
            SyncRequestState::Started | SyncRequestState::Running => Self::Began { before },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SyncNote {
    /// Nothing to say.
    Quiet,
    Syncing,
    /// How the sync ended. The flag marks a bank that needs someone.
    Ended(String, bool),
    /// Nothing began, and when to ask again.
    Waiting(String),
    /// Nothing asked yet, and a bank has few requests left today.
    NearlySpent(String),
}

impl SyncNote {
    /// The words of the line, empty for none, and whether they flag a bank.
    pub(crate) fn words(&self) -> (&str, bool) {
        match self {
            Self::Quiet => ("", false),
            // The button says so itself; a line that came and went would move the page.
            Self::Syncing => ("", false),
            Self::Ended(words, is_bad) => (words.as_str(), *is_bad),
            Self::Waiting(words) => (words.as_str(), false),
            Self::NearlySpent(words) => (words.as_str(), true),
        }
    }
}

/// When the newest sync of any bank worked.
pub(crate) fn newest_sync(connections: &[BankConnection]) -> Option<i64> {
    connections
        .iter()
        .filter_map(|connection| connection.last_sync_at)
        .max()
}

fn is_waiting_on_someone(connection: &BankConnection) -> bool {
    matches!(
        connection.state,
        SyncState::NeedsReconnect | SyncState::Failed
    )
}

/// How a finished sync reads: when the banks that work last synced, then any bank that needs
/// someone.
fn ended(connections: &[BankConnection], now: i64) -> SyncNote {
    let synced = connections
        .iter()
        .filter(|connection| connection.state == SyncState::Ok)
        .filter_map(|connection| connection.last_sync_at)
        .max()
        .map(|at| format!("Synced {}", ago(now, at)));
    let bad: Vec<&BankConnection> = connections
        .iter()
        .filter(|connection| is_waiting_on_someone(connection))
        .collect();
    let trouble = match bad.as_slice() {
        [] => None,
        [one] if one.state == SyncState::NeedsReconnect => {
            Some(format!("{} needs reconnecting", one.institution))
        }
        [one] => Some(format!("{} could not sync", one.institution)),
        many => Some(format!("{} banks need attention", many.len())),
    };
    match (synced, trouble) {
        (Some(synced), Some(trouble)) => SyncNote::Ended(format!("{synced}. {trouble}."), true),
        (Some(synced), None) => SyncNote::Ended(synced, false),
        (None, Some(trouble)) => SyncNote::Ended(format!("{trouble}."), true),
        (None, None) => SyncNote::Quiet,
    }
}

/// The line for what was asked and what the banks say now. `looks_left` are the looks the
/// shell still owes the request.
pub(crate) fn sync_note(
    asked: Option<Asked>,
    connections: &[BankConnection],
    looks_left: u8,
    now: i64,
) -> SyncNote {
    let is_syncing = connections
        .iter()
        .any(|connection| connection.state == SyncState::Syncing);
    match asked {
        // A sync under way shows whoever started it: a schedule, another person, this press.
        _ if is_syncing => SyncNote::Syncing,
        None | Some(Asked::Refused) => {
            nearly_spent_words(connections, now).map_or(SyncNote::Quiet, SyncNote::NearlySpent)
        }
        Some(Asked::Sent) => SyncNote::Syncing,
        Some(Asked::Waits(retry_after_secs)) => {
            SyncNote::Waiting(sync_wait_words(retry_after_secs))
        }
        // The answer can come before the server marks a bank as syncing: the looks cover it.
        Some(Asked::Began { before }) if looks_left > 0 && newest_sync(connections) == before => {
            SyncNote::Syncing
        }
        Some(Asked::Began { .. }) => ended(connections, now),
    }
}
