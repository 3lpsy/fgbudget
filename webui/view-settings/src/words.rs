use fgbudget_webui_model::{ApiKey, BankConnection, SyncState, ago};

/// The line under a key: what it may do and when it was last used.
pub(crate) fn key_line(key: &ApiKey, now: i64) -> String {
    let created = format!("Made {}", ago(now, key.created_at));
    match key.last_used_at {
        Some(at) => format!("{created}, used {}", ago(now, at)),
        None => format!("{created}, never used"),
    }
}

/// The keys still in force, newest first. Revoked ones are history and are not listed.
pub(crate) fn live_keys(keys: &[ApiKey]) -> Vec<ApiKey> {
    let mut live: Vec<ApiKey> = keys
        .iter()
        .filter(|key| key.revoked_at.is_none())
        .cloned()
        .collect();
    live.sort_by_key(|key| std::cmp::Reverse(key.created_at));
    live
}

/// Why a key cannot be made under `name`, if it cannot.
pub(crate) fn key_name_problem(name: &str) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() {
        Some("Name the key after what will use it")
    } else if name.chars().count() > 64 {
        Some("Keep the name under 64 characters")
    } else {
        None
    }
}

/// A bank link's state in words, and whether it needs someone.
pub(crate) fn connection_line(connection: &BankConnection, now: i64) -> (String, bool) {
    let accounts = match connection.account_ids.len() {
        1 => "1 account".to_owned(),
        count => format!("{count} accounts"),
    };
    match (connection.state, connection.last_sync_at) {
        (SyncState::NeedsReconnect, _) => (format!("{accounts}. The link expired"), true),
        (SyncState::Failed, _) => (
            format!(
                "{accounts}. {}",
                connection
                    .message
                    .as_deref()
                    .unwrap_or("The last sync failed")
            ),
            true,
        ),
        (SyncState::Syncing, _) => (format!("{accounts}. Syncing"), false),
        (_, Some(at)) => (format!("{accounts}. Synced {}", ago(now, at)), false),
        (_, None) => (accounts, false),
    }
}
