//! Holds the bank stops reporting: one booked under another id settles in place, one the bank
//! dropped is retired once it is old enough and asked for, and comes back if reported again.
//! Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncSummary};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, Home, at, bank_account, bank_transaction,
};
use fgbudget_simplefin::Limits;
use serde_json::{Value, json};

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

fn hold(id: &str, day: &str, amount: &str, payee: &str) -> Value {
    let mut pending = bank_transaction(id, day, amount, payee);
    pending["pending"] = Value::Bool(true);
    pending
}

fn grocery() -> Value {
    bank_transaction("T-0", "2026-03-03", "-20.00", "Pelican Grocery")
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
async fn holds_are_asked_for_by_default_and_never_put_the_account_off_its_bank() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let dinner = hold("P-1", "2026-03-05", "-40.00", "Harbor Diner");
    bank.set_accounts(checking("80.00", vec![grocery(), dinner.clone()]));
    let first = synced(&sync, &id, "2026-03-06").await;
    assert!(bank.queries().pop().unwrap().contains("pending=1"));
    assert_eq!(first.added.len(), 2, "{first:?}");
    // The bank's balance is what posted, and so is the cleared balance beside it.
    assert_eq!(home.cleared_balance(ACCOUNT).await, 8_000);

    // Level while the hold waits: the usual overlap, no catch-up and no notice.
    let again = synced(&sync, &id, "2026-03-07").await;
    assert!(asked_from(&bank, "2026-02-24"), "{:?}", bank.queries());
    assert!(
        again.added.is_empty() && again.notices.is_empty(),
        "{again:?}"
    );
    assert_eq!((again.unchanged, again.dropped_holds), (2, 0), "{again:?}");
}

#[tokio::test]
async fn holds_booked_under_another_id_settle_in_place_and_are_never_added_twice() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let dinner = hold("P-1", "2026-03-05", "-40.00", "Harbor Diner");
    bank.set_accounts(checking("80.00", vec![grocery(), dinner]));
    let first = synced(&sync, &id, "2026-03-06").await;
    assert_eq!(first.added.len(), 2, "{first:?}");
    let rows = home.transactions().await;
    let held = rows.iter().find(|row| !row.cleared).unwrap().id.clone();
    home.categorize(&held, Some(FOOD), at("2026-03-06")).await;

    // Booked with the tip, a day later, under an id the budget has never seen.
    let booked = bank_transaction("T-9", "2026-03-06", "-48.00", "Harbor Diner 204");
    bank.set_accounts(checking("32.00", vec![grocery(), booked.clone()]));
    let settled = synced(&sync, &id, "2026-03-08").await;
    assert_eq!(
        (settled.added.len(), settled.updated),
        (0, 1),
        "{settled:?}"
    );
    assert!(settled.near_misses.is_empty(), "{settled:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let row = home.transaction(&held).await.unwrap();
    assert_eq!((row.amount, row.cleared), (-4800, true));
    assert_eq!(row.imported_id.as_deref(), Some("T-9"));
    assert_eq!(row.category.as_deref(), Some(FOOD));
    assert_eq!(home.cleared_balance(ACCOUNT).await, 3_200);

    // The booking again, and the old hold's id never: nothing is added or retired.
    let quiet = synced(&sync, &id, "2026-03-20").await;
    assert!(quiet.added.is_empty(), "{quiet:?}");
    assert_eq!((quiet.updated, quiet.dropped_holds), (0, 0), "{quiet:?}");
    assert_eq!(home.transactions().await.len(), 2);
}

#[tokio::test]
async fn holds_the_bank_dropped_are_retired_when_old_and_come_back_under_their_id() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let fuel = hold("P-1", "2026-03-05", "-1.00", "Compass Fuel");
    bank.set_accounts(checking("80.00", vec![grocery(), fuel]));
    let first = synced(&sync, &id, "2026-03-06").await;
    assert_eq!(first.added.len(), 2, "{first:?}");

    // Booked at a very different amount under another id: added, and the hold is left.
    let booked = bank_transaction("T-9", "2026-03-06", "-45.00", "Compass Fuel");
    bank.set_accounts(checking("35.00", vec![grocery(), booked.clone()]));
    let added = synced(&sync, &id, "2026-03-08").await;
    assert_eq!(
        (added.added.len(), added.dropped_holds),
        (1, 0),
        "{added:?}"
    );
    assert_eq!(home.transactions().await.len(), 3);

    // A week after the hold, an answer that covers its day and leaves it out retires it.
    let retired = synced(&sync, &id, "2026-03-12").await;
    assert_eq!(
        (retired.added.len(), retired.dropped_holds),
        (0, 1),
        "{retired:?}"
    );
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| row.cleared));
    assert_eq!(home.cleared_balance(ACCOUNT).await, 3_500);

    // The bank reports the hold again after all: the same row is back, not a new one.
    let back = hold("P-1", "2026-03-05", "-1.00", "Compass Fuel");
    bank.set_accounts(checking("35.00", vec![grocery(), booked, back]));
    let revived = synced(&sync, &id, "2026-03-13").await;
    assert!(revived.added.is_empty(), "{revived:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 3, "{rows:?}");
    let hold = rows.iter().find(|row| !row.cleared).unwrap();
    assert_eq!(
        (hold.amount, hold.imported_id.as_deref()),
        (-100, Some("P-1"))
    );
    assert!(first.added.contains(&hold.id));
}

#[tokio::test]
async fn holds_are_kept_while_young_or_when_the_bridge_reports_errors() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let dinner = hold("P-1", "2026-03-05", "-40.00", "Harbor Diner");
    bank.set_accounts(checking("80.00", vec![grocery(), dinner]));
    synced(&sync, &id, "2026-03-06").await;

    // Gone from the answer after three days: too soon to say it was dropped.
    bank.set_accounts(checking("80.00", vec![grocery()]));
    let young = synced(&sync, &id, "2026-03-08").await;
    assert_eq!(young.dropped_holds, 0, "{young:?}");

    // Old enough, but the bridge says its data may be incomplete.
    bank.set_errors(vec![json!({
        "code": "act.missingdata", "msg": "Some transactions may be missing",
        "account_id": "ACT-1",
    })]);
    let unsure = synced(&sync, &id, "2026-03-14").await;
    assert_eq!(unsure.dropped_holds, 0, "{unsure:?}");
    assert_eq!(home.transactions().await.len(), 2);

    // A clean answer, with no row at all for the account, retires it.
    bank.set_errors(Vec::new());
    bank.set_accounts(checking("80.00", Vec::new()));
    let clean = synced(&sync, &id, "2026-03-15").await;
    assert_eq!(clean.dropped_holds, 1, "{clean:?}");
    assert_eq!(home.transactions().await.len(), 1);
}

#[tokio::test]
async fn holds_retired_before_their_booking_was_listed_come_back_as_that_booking() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let dinner = hold("P-1", "2026-03-05", "-40.00", "Harbor Diner");
    bank.set_accounts(checking("80.00", vec![grocery(), dinner]));
    synced(&sync, &id, "2026-03-06").await;
    let rows = home.transactions().await;
    let held = rows.iter().find(|row| !row.cleared).unwrap().id.clone();
    home.categorize(&held, Some(FOOD), at("2026-03-06")).await;

    // The hold leaves the answer and the bridge lists no booking for more than a week.
    bank.set_accounts(checking("80.00", vec![grocery()]));
    let retired = synced(&sync, &id, "2026-03-13").await;
    assert_eq!(retired.dropped_holds, 1, "{retired:?}");
    assert!(home.transaction(&held).await.is_none());

    // The booking is listed at last, under another id: the retired row is that purchase.
    let booked = bank_transaction("T-9", "2026-03-07", "-48.00", "Harbor Diner");
    bank.set_accounts(checking("32.00", vec![grocery(), booked]));
    let late = synced(&sync, &id, "2026-03-15").await;
    assert_eq!((late.added.len(), late.updated), (0, 1), "{late:?}");
    let row = home.transaction(&held).await.unwrap();
    assert_eq!((row.amount, row.cleared), (-4800, true));
    assert_eq!(row.imported_id.as_deref(), Some("T-9"));
    assert_eq!(row.category.as_deref(), Some(FOOD));
    assert_eq!(home.transactions().await.len(), 2);
}
