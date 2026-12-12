use fgbudget_webui_model::{Account, AccountKind, AccountSync, SyncState};

use crate::entries::sync_summary;
use crate::shell::badge;

fn account(state: SyncState, last_sync_at: Option<i64>) -> Account {
    Account {
        id: "a".into(),
        name: "Checking".into(),
        kind: AccountKind::Checking,
        on_budget: true,
        closed: false,
        balance: 0,
        cleared_balance: 0,
        uncleared_count: 0,
        pending_count: 0,
        last_reconciled: None,
        updated: None,
        sync: AccountSync {
            state,
            connection_id: None,
            last_sync_at,
            message: None,
            bank_balance: None,
            bank_balance_at: None,
            difference: None,
            institution: None,
        },
    }
}

#[test]
fn the_sync_line_reports_the_newest_sync_unless_a_bank_needs_someone() {
    let fresh = [
        account(SyncState::Ok, Some(520)),
        account(SyncState::Manual, None),
        account(SyncState::Ok, Some(100)),
    ];
    let summary = sync_summary(&fresh, 1_000);
    assert_eq!(
        (summary.text.as_str(), summary.needs_attention),
        ("Synced 8 min ago", false)
    );

    let stale = [
        account(SyncState::Ok, Some(990)),
        account(SyncState::NeedsReconnect, Some(0)),
    ];
    let summary = sync_summary(&stale, 1_000);
    assert_eq!(
        (summary.text.as_str(), summary.needs_attention),
        ("1 bank needs you", true)
    );

    assert_eq!(
        sync_summary(&[account(SyncState::Manual, None)], 1_000).text,
        "No bank linked"
    );
}

#[test]
fn the_inbox_badge_adds_the_proposals_that_wait_and_nothing_without_them() {
    assert_eq!(badge(7, Some(3)), 10);
    assert_eq!(badge(7, None), 7);
    assert_eq!(badge(0, Some(0)), 0);
}
