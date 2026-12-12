//! A bridge that names accounts or transactions anew must not import a row twice. Every
//! bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncState, SyncSummary};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_simplefin::Limits;
use serde_json::Value;

const IDS_CHANGED: &str =
    "The bank bridge now names these accounts differently. Nothing was imported.";

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (http, budgets) = (reqwest::Client::new(), Arc::clone(&home.budgets));
    let (limits, settings) = (Limits::default(), Settings::default());
    BankSync::new(home.db.clone(), budgets, http, limits, key, settings).unwrap()
}

fn checking(id: &str, rows: Vec<Value>) -> Vec<Value> {
    vec![bank_account(id, "Everyday Checking", "1204.50", rows)]
}

/// Two purchases as the bank first reported them, under ids that start with `prefix`.
fn purchases(prefix: &str) -> Vec<Value> {
    vec![
        bank_transaction(
            &format!("{prefix}-1"),
            "2026-03-05",
            "-12.34",
            "Pelican Grocery",
        ),
        bank_transaction(
            &format!("{prefix}-2"),
            "2026-03-07",
            "-5.00",
            "Lantern Coffee",
        ),
    ]
}

/// A connection with ACT-1 linked, synced once on the tenth with two purchases.
async fn synced_once(home: &Home, bank: &FakeBank) -> (Arc<BankSync>, String, SyncSummary) {
    let sync = service(home);
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let id = connection.unwrap().id;
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &id, link, at("2026-03-02"))
        .await
        .unwrap();
    bank.set_accounts(checking("ACT-1", purchases("T")));
    let first = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    (sync, id, first)
}

#[tokio::test]
async fn renumbered_a_first_sync_imports_what_the_bank_reports() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let (_, _, first) = synced_once(&home, &bank).await;
    assert_eq!(first.state, SyncState::Working, "{first:?}");
    assert_eq!(first.added.len(), 2);
    assert_eq!(first.starting_balances.len(), 1);
}

#[tokio::test]
async fn renumbered_a_sync_with_known_ids_and_a_new_row_imports_the_new_row() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let (sync, id, _) = synced_once(&home, &bank).await;
    let mut rows = purchases("T");
    // The same coffee again the next day is a new purchase: its neighbours are known.
    rows.push(bank_transaction(
        "T-3",
        "2026-03-07",
        "-5.00",
        "Lantern Coffee",
    ));
    bank.set_accounts(checking("ACT-1", rows));
    let again = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(again.state, SyncState::Working, "{again:?}");
    assert_eq!((again.added.len(), again.unchanged), (1, 2), "{again:?}");
}

#[tokio::test]
async fn renumbered_a_quiet_account_and_new_rows_alone_are_imported() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let (sync, id, _) = synced_once(&home, &bank).await;
    bank.set_accounts(checking("ACT-1", Vec::new()));
    let quiet = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(quiet.state, SyncState::Working, "{quiet:?}");
    assert!(
        quiet.added.is_empty() && quiet.notices.is_empty(),
        "{quiet:?}"
    );
    // Rows of days nothing was imported on match no stored row, whatever their ids.
    let new = bank_transaction("N-9", "2026-03-11", "-30.00", "Quill Hardware");
    bank.set_accounts(checking("ACT-1", vec![new]));
    let later = sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    assert_eq!(later.state, SyncState::Working, "{later:?}");
    assert_eq!(later.added.len(), 1);
}

#[tokio::test]
async fn renumbered_transactions_under_new_ids_are_not_imported_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let (sync, id, _) = synced_once(&home, &bank).await;
    let (rows, settled) = (home.transactions().await, home.starting_balances().await);
    let before = sync.connections(FILE).await.unwrap().remove(0);

    let mut renamed = purchases("X");
    renamed.push(bank_transaction(
        "X-3",
        "2026-03-10",
        "-8.00",
        "Quill Hardware",
    ));
    bank.set_accounts(checking("ACT-1", renamed));
    let held = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();

    assert_eq!(held.state, SyncState::Failed, "{held:?}");
    assert_eq!(held.message.as_deref(), Some(IDS_CHANGED));
    assert!(held.added.is_empty() && held.updated == 0, "{held:?}");
    assert_eq!(held.notices, [format!("Everyday Checking: {IDS_CHANGED}")]);
    assert!(!held.accounts[0].is_imported);
    assert_eq!(home.transactions().await, rows);
    assert_eq!(home.starting_balances().await, settled);
    // The link is not marked synced, so the same days are asked again next time.
    let after = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(after.links[0].last_balance, before.links[0].last_balance);

    // The old ids again: the sync works as before.
    bank.set_accounts(checking("ACT-1", purchases("T")));
    let healed = sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    assert_eq!(healed.state, SyncState::Working, "{healed:?}");
    assert_eq!((healed.added.len(), healed.unchanged), (0, 2));
}

#[tokio::test]
async fn renumbered_accounts_under_new_ids_fail_the_sync_and_import_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let (sync, id, _) = synced_once(&home, &bank).await;
    let rows = home.transactions().await;

    let new = bank_transaction("T-9", "2026-03-10", "-8.00", "Quill Hardware");
    bank.set_accounts(checking("ACT-NEW-1", vec![new]));
    let held = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();

    assert_eq!(held.state, SyncState::Failed, "{held:?}");
    assert_eq!(held.message.as_deref(), Some(IDS_CHANGED));
    assert!(held.added.is_empty(), "{held:?}");
    assert_eq!(home.transactions().await, rows);
    // The link stands: nothing says the account is gone.
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.account_ids, [ACCOUNT]);
    assert_eq!(view.links.len(), 1);
}
