//! A sync reads further back while an account is off from its bank's balance, and says so
//! when that did not bring the two level. Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncSummary};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_simplefin::Limits;
use serde_json::Value;

const STILL: &str = "still differs from the bank's balance";

fn service(home: &Home) -> Arc<BankSync> {
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        Settings::default(),
    )
    .unwrap()
}

fn checking(balance: &str, transactions: Vec<Value>) -> Vec<Value> {
    vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        balance,
        transactions,
    )]
}

fn grocery() -> Value {
    bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery")
}

/// Connects the bank and links its one account from the first of January.
async fn linked(bank: &FakeBank, sync: &Arc<BankSync>) -> String {
    let connection = sync
        .connect(FILE, &bank.token(), at("2026-03-02"))
        .await
        .unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-01-01".parse().unwrap()),
    };
    sync.link_account(FILE, &connection.id, link, at("2026-03-02"))
        .await
        .unwrap();
    connection.id
}

/// Syncs on `day`; the bank answers, so the connection is left without a message.
async fn synced(sync: &Arc<BankSync>, id: &str, day: &str) -> SyncSummary {
    let summary = sync.sync_connection(id, at(day)).await.unwrap();
    assert!(summary.message.is_none(), "{summary:?}");
    summary
}

/// Whether the last read asked from the UTC midnight of `from`.
fn asked_from(bank: &FakeBank, from: &str) -> bool {
    let midnight = at(from).timestamp() - 12 * 3600;
    let query = bank.queries().pop().unwrap();
    query.contains(&format!("start-date={midnight}&"))
}

fn is_noted(summary: &SyncSummary) -> bool {
    summary.notices.iter().any(|notice| notice.contains(STILL))
}

#[tokio::test]
async fn catch_up_a_level_account_asks_only_the_overlap_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking("100.00", vec![grocery()]));
    synced(&sync, &id, "2026-03-10").await;
    assert!(asked_from(&bank, "2026-01-01"));

    let again = synced(&sync, &id, "2026-03-11").await;
    assert!(asked_from(&bank, "2026-02-28"), "{:?}", bank.queries());
    assert!(!is_noted(&again), "{again:?}");
}

#[tokio::test]
async fn catch_up_an_account_off_from_its_bank_is_read_thirty_days_back_until_it_is_level() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking("100.00", vec![grocery()]));
    synced(&sync, &id, "2026-03-10").await;

    // The bank's balance holds a purchase the bridge does not list yet.
    bank.set_accounts(checking("95.00", vec![grocery()]));
    let first = synced(&sync, &id, "2026-03-12").await;
    assert!(asked_from(&bank, "2026-02-28"), "{:?}", bank.queries());
    assert!(!is_noted(&first), "{first:?}");

    // Off at the last sync: thirty days before it, and a notice while it stays off.
    let second = synced(&sync, &id, "2026-03-13").await;
    assert!(asked_from(&bank, "2026-02-10"), "{:?}", bank.queries());
    assert!(is_noted(&second), "{second:?}");
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert!(view.notices.iter().any(|notice| notice.contains(STILL)));

    // Listed a week later under a day the overlap alone would have passed by.
    let late = bank_transaction("T-2", "2026-03-04", "-5.00", "Lantern Coffee");
    bank.set_accounts(checking("95.00", vec![grocery(), late]));
    let third = synced(&sync, &id, "2026-03-20").await;
    assert!(asked_from(&bank, "2026-02-11"), "{:?}", bank.queries());
    assert_eq!(third.added.len(), 1, "{third:?}");
    assert!(!is_noted(&third), "{third:?}");
    assert_eq!(home.cleared_balance(ACCOUNT).await, 9_500);

    let level = synced(&sync, &id, "2026-03-21").await;
    assert!(asked_from(&bank, "2026-03-10"), "{:?}", bank.queries());
    assert!(level.added.is_empty() && !is_noted(&level), "{level:?}");
}
