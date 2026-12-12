//! Bank sync against a fake bridge on loopback and a budget on a temporary data directory.
//! Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{
    BankSync, BankSyncError, ConnectionState, LinkInput, SealKey, Settings, SyncState,
};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, Home, at, bank_account, bank_transaction,
};
use fgbudget_queries::list_bank_connections;
use fgbudget_simplefin::Limits;
use serde_json::Value;

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        key,
        Settings::default(),
    )
    .unwrap()
}

fn checking(transactions: Vec<Value>) -> Vec<Value> {
    vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "1204.50",
        transactions,
    )]
}

/// Connects the bank and links its one account to the budget's, from the first of March.
async fn linked(bank: &FakeBank, sync: &Arc<BankSync>) -> String {
    let connection = sync
        .connect(FILE, &bank.token(), at("2026-03-02"))
        .await
        .unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &connection.id, link, at("2026-03-02"))
        .await
        .unwrap();
    connection.id
}

#[tokio::test]
async fn first_sync_imports_what_the_bank_reports() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", "2026-03-07", "-5.00", "Lantern Coffee"),
    ]));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{:?}", summary.message);
    assert_eq!(summary.added.len(), 2, "{summary:?}");

    let rows = home.transactions().await;
    let mut amounts: Vec<i64> = rows.iter().map(|row| row.amount).collect();
    amounts.sort_unstable();
    assert_eq!(amounts, [-1234, -500]);
    assert!(
        rows.iter()
            .all(|row| row.imported_id.is_some() && row.payee.is_some())
    );
    assert!(
        rows.iter()
            .all(|row| row.account.as_deref() == Some(ACCOUNT))
    );

    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.state, ConnectionState::Working);
    assert_eq!(view.institution, "Harbor Credit Union");
    assert_eq!(view.last_sync_at, Some(at("2026-03-10")));
    assert_eq!(view.account_ids, [ACCOUNT]);
    assert_eq!(view.links[0].last_balance, Some(120_450));
}

#[tokio::test]
async fn second_sync_adds_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", "2026-03-07", "-5.00", "Lantern Coffee"),
    ]));
    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let before = home.transactions().await;

    let again = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(again.state, SyncState::Working);
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!((again.updated, again.unchanged), (0, 2), "{again:?}");
    assert_eq!(home.transactions().await, before);
    assert_eq!(bank.queries().len(), 2);
}

#[tokio::test]
async fn a_phone_entered_transaction_is_merged_not_duplicated() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let entered = home
        .enter("2026-03-04", -1234, Some("Pelican Grocery"), Some(FOOD))
        .await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert!(summary.added.is_empty(), "{summary:?}");
    assert_eq!(summary.updated, 1, "{summary:?}");
    assert!(summary.near_misses.is_empty());

    let rows = home.transactions().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, entered);
    assert!(rows[0].imported_id.is_some());
    assert_eq!(rows[0].category.as_deref(), Some(FOOD));
}

#[tokio::test]
async fn a_close_but_different_amount_is_added_and_reported_as_a_near_miss() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let entered = home
        .enter("2026-03-04", -4000, Some("Harbor Vet"), Some(FOOD))
        .await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-9",
        "2026-03-05",
        "-45.00",
        "Harbor Vet",
    )]));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(summary.added.len(), 1, "{summary:?}");
    assert_eq!(summary.near_misses.len(), 1, "{summary:?}");
    assert_eq!(summary.near_misses[0].bank_transaction, summary.added[0]);
    assert_eq!(summary.near_misses[0].entered_transaction, entered);
    assert_eq!(home.transactions().await.len(), 2);
}

#[tokio::test]
async fn a_bank_error_marks_the_connection_failed_and_imports_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));
    bank.fail(Some(500));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(summary.state, SyncState::Failed);
    assert!(summary.message.is_some());
    assert!(home.transactions().await.is_empty());

    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.state, ConnectionState::Failed);
    assert!(view.message.is_some());
    assert_eq!(view.last_sync_at, None);
}

#[tokio::test]
async fn a_refused_access_url_asks_for_a_reconnect_and_a_new_token_heals_it() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));
    bank.fail(Some(403));

    let refused = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(refused.state, SyncState::NeedsReconnect);
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.state, ConnectionState::NeedsReconnect);

    // The first token is spent, so the bridge refuses it.
    let spent = sync
        .reconnect(FILE, &id, &bank.token(), at("2026-03-10"))
        .await;
    assert!(matches!(spent, Err(BankSyncError::Refused(_))), "{spent:?}");

    bank.renew_token();
    bank.fail(None);
    sync.reconnect(FILE, &id, &bank.token(), at("2026-03-10"))
        .await
        .unwrap();
    let healed = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(healed.state, SyncState::Working, "{:?}", healed.message);
    assert_eq!(healed.added.len(), 1);
}

#[tokio::test]
async fn the_access_url_is_stored_sealed() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    linked(&bank, &sync).await;
    let rows = list_bank_connections(&home.db, FILE).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].access_url_sealed.starts_with("v1:"));
    assert!(!rows[0].access_url_sealed.contains("invented-pass"));
    assert!(!format!("{:?}", sync.connections(FILE).await.unwrap()).contains("invented-pass"));
}

#[tokio::test]
async fn a_connection_of_another_file_is_not_found() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let other = sync.disconnect("file-2", &id).await;
    assert!(
        matches!(other, Err(BankSyncError::NotFound(_))),
        "{other:?}"
    );
    sync.disconnect(FILE, &id).await.unwrap();
    assert!(sync.connections(FILE).await.unwrap().is_empty());
}

fn coffees() -> Vec<Value> {
    checking(vec![
        bank_transaction("T-1", "2026-03-05", "-5.00", "Lantern Coffee"),
        bank_transaction("T-2", "2026-03-05", "-5.00", "Lantern Coffee"),
    ])
}

#[tokio::test]
async fn match_two_identical_purchases_on_one_day_stay_two_through_a_resync() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(coffees());

    let first = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(first.added.len(), 2, "{first:?}");
    let again = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!((again.added.len(), again.unchanged), (0, 2), "{again:?}");
    assert!(again.near_misses.is_empty(), "{again:?}");
    assert_eq!(home.transactions().await.len(), 2);
}

#[tokio::test]
async fn match_one_hand_entry_takes_only_one_of_two_identical_bank_rows() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let entered = home
        .enter("2026-03-05", -500, Some("Lantern Coffee"), Some(FOOD))
        .await;
    bank.set_accounts(coffees());

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(
        (summary.added.len(), summary.updated),
        (1, 1),
        "{summary:?}"
    );
    assert!(summary.near_misses.is_empty(), "{summary:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.imported_id.is_some()));
    assert_ne!(rows[0].imported_id, rows[1].imported_id);
    assert!(rows.iter().any(|row| row.id == entered));
}

#[tokio::test]
async fn match_a_refund_is_added_beside_its_purchase() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let entered = home
        .enter("2026-03-04", -1234, Some("Pelican Grocery"), Some(FOOD))
        .await;
    bank.set_accounts(checking(vec![
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", "2026-03-06", "12.34", "Pelican Grocery"),
    ]));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(
        (summary.added.len(), summary.updated),
        (1, 1),
        "{summary:?}"
    );
    assert!(summary.near_misses.is_empty(), "{summary:?}");
    let rows = home.transactions().await;
    let mut amounts: Vec<i64> = rows.iter().map(|row| row.amount).collect();
    amounts.sort_unstable();
    assert_eq!(amounts, [-1234, 1234]);
    let purchase = home.transaction(&entered).await.unwrap();
    assert_eq!(purchase.amount, -1234);
}

#[tokio::test]
async fn match_unlinking_and_linking_again_imports_nothing_twice() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(coffees());
    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let before = home.transactions().await;

    sync.unlink_account(FILE, &id, "ACT-1").await.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &id, link, at("2026-03-11"))
        .await
        .unwrap();
    let again = sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!(home.transactions().await, before);
}

#[tokio::test]
async fn match_a_deleted_import_stays_deleted_and_is_not_written_to() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let grocery = |payee| checking(vec![bank_transaction("T-1", "2026-03-05", "-12.34", payee)]);
    bank.set_accounts(grocery("Pelican Grocery"));
    let first = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    home.delete(&first.added[0], at("2026-03-10")).await;

    // The bank words the same transaction differently later on.
    bank.set_accounts(grocery("Pelican Grocery 0042"));
    let again = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!(again.updated, 0, "{again:?}");
    assert!(home.transactions().await.is_empty());
}

#[tokio::test]
async fn change_a_link_given_an_earlier_start_is_read_from_that_start() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));
    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let asked = bank.queries().len();

    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-02-01".parse().unwrap()),
    };
    sync.link_account(FILE, &id, link, at("2026-03-11"))
        .await
        .unwrap();
    sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    // Midnight UTC of the first of February, not the overlap before the last sync.
    let february = at("2026-02-01").timestamp() - 12 * 3600;
    let queries = bank.queries();
    assert!(
        queries[asked..]
            .iter()
            .any(|query| query.contains(&format!("start-date={february}"))),
        "{queries:?}"
    );
}

#[tokio::test]
async fn change_a_closed_account_is_not_asked_for_until_it_is_reopened() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    // In and out again: a zero balance closes the account instead of deleting it.
    home.enter("2026-03-02", 700, None, None).await;
    home.enter("2026-03-02", -700, None, None).await;
    home.close_account(ACCOUNT, at("2026-03-03")).await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));

    let closed = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert!(closed.added.is_empty(), "{closed:?}");
    assert_eq!(closed.notices.len(), 1, "{closed:?}");
    assert!(bank.queries().is_empty(), "a closed account was asked for");

    home.reopen_account(ACCOUNT, at("2026-03-10")).await;
    let reopened = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(reopened.added.len(), 1, "{reopened:?}");
    assert_eq!(bank.queries().len(), 1);
}

#[tokio::test]
async fn match_a_purchase_entered_after_its_import_is_reported_once_as_a_possible_duplicate() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-12.34",
        "Pelican Grocery",
    )]));
    let first = sync.sync_connection(&id, at("2026-03-06")).await.unwrap();
    assert!(first.near_misses.is_empty(), "{first:?}");

    // The bank was first; the same purchase is typed in on a phone afterwards.
    let entered = home
        .enter("2026-03-06", -1234, Some("Pelican Grocery"), Some(FOOD))
        .await;
    let again = sync.sync_connection(&id, at("2026-03-07")).await.unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!(again.near_misses.len(), 1, "{again:?}");
    assert_eq!(again.near_misses[0].bank_transaction, first.added[0]);
    assert_eq!(again.near_misses[0].entered_transaction, entered);
    // Nothing is merged without a person: both rows stay as they are.
    assert_eq!(home.transactions().await.len(), 2);
}

#[tokio::test]
async fn match_a_purchase_entered_after_its_import_with_the_tip_is_reported_too() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let dinner = bank_transaction("T-1", "2026-03-05", "-48.00", "Harbor Diner");
    bank.set_accounts(checking(vec![dinner]));
    let first = sync.sync_connection(&id, at("2026-03-06")).await.unwrap();

    // Typed in afterwards from the slip, before the tip; and something far in amount.
    let entered = home
        .enter("2026-03-06", -4000, Some("Harbor Diner"), Some(FOOD))
        .await;
    home.enter("2026-03-06", -900, Some("Lantern Coffee"), None)
        .await;
    let again = sync.sync_connection(&id, at("2026-03-07")).await.unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!(again.near_misses.len(), 1, "{again:?}");
    assert_eq!(again.near_misses[0].bank_transaction, first.added[0]);
    assert_eq!(again.near_misses[0].entered_transaction, entered);
    assert_eq!(home.transactions().await.len(), 3);
}

fn pending_service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let settings = Settings {
        include_pending: true,
        ..Settings::default()
    };
    let client = reqwest::Client::new();
    let budgets = Arc::clone(&home.budgets);
    BankSync::new(
        home.db.clone(),
        budgets,
        client,
        Limits::default(),
        key,
        settings,
    )
    .unwrap()
}

/// A dinner the bank has not booked yet.
fn hold(id: &str) -> Value {
    let mut pending = bank_transaction(id, "2026-03-05", "-40.00", "Harbor Diner");
    pending["pending"] = Value::Bool(true);
    pending
}

#[tokio::test]
async fn match_a_pending_row_takes_the_posted_amount_under_the_same_id() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = pending_service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![hold("T-1")]));
    let first = sync.sync_connection(&id, at("2026-03-06")).await.unwrap();
    assert_eq!(first.added.len(), 1, "{first:?}");
    let held = home.transaction(&first.added[0]).await.unwrap();
    assert_eq!((held.amount, held.cleared), (-4000, false));

    // It posts with the tip, under the id it had.
    bank.set_accounts(checking(vec![bank_transaction(
        "T-1",
        "2026-03-05",
        "-48.00",
        "Harbor Diner",
    )]));
    let again = sync.sync_connection(&id, at("2026-03-08")).await.unwrap();
    assert_eq!((again.added.len(), again.updated), (0, 1), "{again:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].amount, rows[0].cleared), (-4800, true));
}

#[tokio::test]
async fn match_a_hold_left_beside_a_booking_that_reads_otherwise_is_reported_not_settled() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = pending_service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(vec![hold("T-1")]));
    let first = sync.sync_connection(&id, at("2026-03-06")).await.unwrap();

    // The hold is gone and a close amount is booked under another id and another name:
    // too unlike to settle (`tests/holds.rs` has the like one), close enough to ask about.
    bank.set_accounts(checking(vec![bank_transaction(
        "T-2",
        "2026-03-06",
        "-48.00",
        "Kestrel Bistro",
    )]));
    let again = sync.sync_connection(&id, at("2026-03-08")).await.unwrap();
    assert_eq!(again.added.len(), 1, "{again:?}");
    assert_eq!(again.near_misses.len(), 1, "{again:?}");
    assert_eq!(again.near_misses[0].bank_transaction, again.added[0]);
    assert_eq!(again.near_misses[0].entered_transaction, first.added[0]);
}
