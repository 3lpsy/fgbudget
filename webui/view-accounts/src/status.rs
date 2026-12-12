use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_model::{Account, AccountKind, BankConnection, Date, SyncState, ago};
use fgbudget_webui_money::amount;

/// What the page says where the banks would be on a server without bank sync: what it is and
/// where it is switched on, so it reads as a choice and not as something broken.
pub(crate) const BANKS_OFF: &str = "Turned on, it brings in your bank's transactions by itself.";

pub(crate) fn icon(kind: AccountKind) -> Icon {
    match kind {
        AccountKind::Credit => Icon::Card,
        AccountKind::Investment => Icon::Chart,
        _ => Icon::Bank,
    }
}

/// What a budget with no account yet says under its title: what an account is for and the
/// ways to get one that this person has.
pub(crate) fn empty_words(can_write: bool, can_connect: bool) -> &'static str {
    match (can_write, can_connect) {
        (false, _) => "Accounts show here once someone adds them.",
        (true, false) => {
            "Add the places your money lives, such as checking, savings and cards, to start entering transactions."
        }
        (true, true) => {
            "Add the places your money lives, such as checking, savings and cards. Enter them by hand, or connect a bank to keep them up to date."
        }
    }
}

/// What the Banks section calls a connection: it is the link to the bridge, not a bank.
pub(crate) const CONNECTION: &str = "SimpleFIN connection";

/// How one linked account stands with its bank, in a word or two. The flag marks one that
/// needs someone. A sync that failed is the connection's to say, once: the link itself stands.
pub(crate) fn link_words(state: SyncState) -> (&'static str, bool) {
    match state {
        SyncState::NeedsReconnect => ("Needs a new sign-in", true),
        SyncState::Syncing => ("Syncing\u{2026}", false),
        SyncState::Ok | SyncState::Failed => ("Linked", false),
        SyncState::Manual => ("Not linked", false),
    }
}

/// What the bank says its balance is, said only when it and the cleared balance disagree.
pub(crate) fn gap_words(account: &Account) -> Option<String> {
    if account.sync.state != SyncState::Ok {
        return None;
    }
    match (account.sync.bank_balance, account.sync.difference) {
        (Some(bank), Some(gap)) if gap != 0 => Some(format!("bank says {}", amount(bank))),
        _ => None,
    }
}

/// An account's status in its parts: the line, what the bank says when it disagrees, shown
/// apart as a difference, and the flag of `status_line`.
pub(crate) fn status_parts(
    account: &Account,
    now: i64,
    today: Date,
) -> (String, Option<String>, bool) {
    let (words, is_bad) = status_line(account, now, today);
    (words, gap_words(account), is_bad)
}

/// The line under an account's name: how fresh its numbers are, short enough for a phone.
/// The flag marks a link that needs someone.
pub(crate) fn status_line(account: &Account, now: i64, today: Date) -> (String, bool) {
    let synced = account.sync.last_sync_at.map(|at| ago(now, at));
    match account.sync.state {
        SyncState::NeedsReconnect => ("Bank link expired".to_owned(), true),
        // Why it failed is said once, on the connection; the account says how old its numbers are.
        SyncState::Failed => (
            synced
                .map(|synced| format!("Last synced {synced}"))
                .unwrap_or_else(|| "Not synced yet".to_owned()),
            false,
        ),
        SyncState::Syncing => ("Syncing\u{2026}".to_owned(), false),
        SyncState::Ok => {
            let synced = synced
                .map(|synced| format!("Synced {synced}"))
                .unwrap_or_else(|| "Linked".to_owned());
            match account.pending_count {
                0 => (synced, false),
                count => (format!("{synced}, {count} pending"), false),
            }
        }
        SyncState::Manual => match account.updated {
            // The day's own label would be "Today, Mon Nov 16": too long for a phone's row.
            Some(date) if date == today => ("Manual, updated today".to_owned(), false),
            Some(date) => (format!("Manual, updated {}", date.label(today)), false),
            None => ("Manual".to_owned(), false),
        },
    }
}

/// What reconciling would have to adjust: the statement minus what the account has cleared.
pub(crate) fn difference(account: &Account, statement_balance: i64) -> i64 {
    statement_balance - account.cleared_balance
}

/// The line under a bank: how many accounts it feeds and how its last sync went. The flag
/// marks a bank that needs someone.
pub(crate) fn bank_line(connection: &BankConnection, now: i64) -> (String, bool) {
    let linked = match connection.account_ids.len() {
        0 => "No account linked".to_owned(),
        1 => "1 account".to_owned(),
        count => format!("{count} accounts"),
    };
    let said = |fallback: &str| {
        connection
            .message
            .clone()
            .unwrap_or_else(|| fallback.to_owned())
    };
    let (state, is_bad) = match (connection.state, connection.last_sync_at) {
        (SyncState::NeedsReconnect, _) => (said("Needs a new sign-in"), true),
        (SyncState::Failed, at) => (failed_words(&said("Last sync failed"), at, now), true),
        (SyncState::Syncing, _) => ("Syncing\u{2026}".to_owned(), false),
        (_, Some(at)) => (format!("Synced {}", ago(now, at)), false),
        (_, None) => ("Not synced yet".to_owned(), false),
    };
    (format!("{linked}. {state}"), is_bad)
}

/// A failed sync on its connection: why, then how long ago one last worked.
fn failed_words(why: &str, last_worked_at: Option<i64>, now: i64) -> String {
    let why = why.trim().trim_end_matches('.');
    match last_worked_at {
        Some(at) => format!("{why}. Last worked {}", ago(now, at)),
        None => format!("{why}. It has not worked yet"),
    }
}

/// What stands beside the bank's own balance of an account: where it is from and how old.
pub(crate) fn bank_balance_words(read_at: Option<i64>, now: i64) -> String {
    match read_at {
        Some(at) => format!("at the bank, {}", ago(now, at)),
        None => "at the bank".to_owned(),
    }
}

/// Said of an account no bank feeds.
pub(crate) const NOT_LINKED: &str = "Not linked";

/// The institution that feeds an account, as the Banks section names it; the connection's
/// own name while the bank has not said whose account it is. Nothing for an unlinked one.
pub(crate) fn fed_by(account: &Account) -> Option<String> {
    account.sync.connection_id.as_ref()?;
    let named = account
        .sync
        .institution
        .clone()
        .filter(|name| !name.is_empty());
    Some(named.unwrap_or_else(|| CONNECTION.to_owned()))
}

/// What the "Net cash" figure adds up, said where a pointer or a screen reader asks.
pub(crate) const NET_CASH: &str =
    "Checking, savings and cash, less what is owed on cards and loans. Investments are left out.";

/// The accounts "Net cash" adds up: every open kind but investments, debts counting against.
pub(crate) fn net_cash(accounts: &[Account]) -> Vec<Account> {
    accounts
        .iter()
        .filter(|account| account.kind != AccountKind::Investment)
        .cloned()
        .collect()
}
