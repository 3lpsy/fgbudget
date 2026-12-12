//! A bridge whose copy of a bank's data stops refreshing: the link remembers how fresh it
//! was, says the feed is behind, and reads back over the whole stall when it resumes.
//! Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncSummary};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_simplefin::Limits;
use serde_json::Value;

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

/// The account as the bridge had it on `fresh`, or as a bridge that keeps up has it.
fn checking(fresh: Option<&str>, transactions: Vec<Value>) -> Vec<Value> {
    let mut account = bank_account("ACT-1", "Everyday Checking", "100.00", transactions);
    if let Some(day) = fresh {
        account["balance-date"] = at(day).timestamp().into();
    }
    vec![account]
}

fn grocery() -> Value {
    bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery")
}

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

#[tokio::test]
async fn fresh_data_is_recorded_with_when_a_row_last_changed() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(Some("2026-03-09"), vec![grocery()]));
    let first = synced(&sync, &id, "2026-03-10").await;
    assert!(first.feeds_behind.is_empty(), "{first:?}");

    bank.set_accounts(checking(Some("2026-03-11"), vec![grocery()]));
    let quiet = synced(&sync, &id, "2026-03-11").await;
    assert!(quiet.added.is_empty() && quiet.feeds_behind.is_empty());
    let link = sync
        .connections(FILE)
        .await
        .unwrap()
        .remove(0)
        .links
        .remove(0);
    assert_eq!(link.balance_date, Some(at("2026-03-11")));
    // The second sync added nothing, so the change is still the first one's.
    assert_eq!(link.last_change_at, Some(at("2026-03-10")));
    assert!(!link.is_feed_behind);
}

#[tokio::test]
async fn fresh_a_stalled_feed_is_flagged_and_read_back_over_the_whole_stall() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(Some("2026-03-10"), vec![grocery()]));
    synced(&sync, &id, "2026-03-10").await;

    // The bridge keeps answering with what it had on the tenth.
    let day_two = synced(&sync, &id, "2026-03-12").await;
    assert!(asked_from(&bank, "2026-02-28"), "{:?}", bank.queries());
    assert!(day_two.feeds_behind.is_empty(), "{day_two:?}");
    let stalled = synced(&sync, &id, "2026-03-16").await;
    assert_eq!(stalled.feeds_behind, [ACCOUNT], "{stalled:?}");
    let link = sync
        .connections(FILE)
        .await
        .unwrap()
        .remove(0)
        .links
        .remove(0);
    assert!(link.is_feed_behind);
    assert_eq!(link.balance_date, Some(at("2026-03-10")));

    // Still stalled a week on: thirty days before the day the data stopped, not the last sync.
    synced(&sync, &id, "2026-03-23").await;
    assert!(asked_from(&bank, "2026-02-08"), "{:?}", bank.queries());

    // It resumes, with a row whose day the overlap before the last sync would have passed by.
    let late = bank_transaction("T-2", "2026-03-11", "-5.00", "Lantern Coffee");
    let mut level = checking(None, vec![grocery(), late]);
    level[0]["balance"] = "95.00".into();
    bank.set_accounts(level);
    let resumed = synced(&sync, &id, "2026-03-27").await;
    assert!(asked_from(&bank, "2026-02-08"), "{:?}", bank.queries());
    assert_eq!(resumed.added.len(), 1, "{resumed:?}");
    assert!(resumed.feeds_behind.is_empty(), "{resumed:?}");

    // Fresh again: the usual overlap, and no flag.
    synced(&sync, &id, "2026-03-28").await;
    assert!(asked_from(&bank, "2026-03-17"), "{:?}", bank.queries());
    let link = sync
        .connections(FILE)
        .await
        .unwrap()
        .remove(0)
        .links
        .remove(0);
    assert!(!link.is_feed_behind);
}

#[tokio::test]
async fn fresh_a_balance_date_that_says_nothing_changes_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let mut account = bank_account("ACT-1", "Everyday Checking", "100.00", vec![grocery()]);
    account["balance-date"] = 0.into();
    bank.set_accounts(vec![account]);
    synced(&sync, &id, "2026-03-10").await;
    let again = synced(&sync, &id, "2026-03-20").await;
    assert!(asked_from(&bank, "2026-02-28"), "{:?}", bank.queries());
    assert!(again.feeds_behind.is_empty(), "{again:?}");
    let link = sync
        .connections(FILE)
        .await
        .unwrap()
        .remove(0)
        .links
        .remove(0);
    assert_eq!(link.balance_date, None);
}
