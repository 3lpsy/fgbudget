//! The starting balance a link's first sync adds, so an account reads what the bank says.
//! Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncSummary};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_changes::{NewAccount, create_account};
use fgbudget_file_store::FileId;
use fgbudget_orm::bank_account_link;
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, apply_changes, now_of};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait, IntoActiveModel};
use serde_json::Value;

const CREDIT: &str = "credit";
const SAVINGS: &str = "savings";
const WALLET: &str = "wallet";

fn service(home: &Home, include_pending: bool) -> Arc<BankSync> {
    let settings = Settings {
        include_pending,
        ..Settings::default()
    };
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        settings,
    )
    .unwrap()
}

/// Opens an account as a person would, with the starting balance they typed, if any.
async fn open(home: &Home, id: &str, offbudget: bool, balance: i64) {
    let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
    let account = NewAccount {
        id: id.to_owned(),
        name: id.to_uppercase(),
        offbudget,
        balance,
    };
    let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    let changes = create_account(budget.db(), now, &account).await.unwrap();
    apply_changes(&mut lease, &home.file, &changes, now.millis)
        .await
        .unwrap();
}

async fn link(sync: &Arc<BankSync>, connection: &str, external: &str, account: &str) {
    let input = LinkInput {
        external_id: external.to_owned(),
        external_name: external.to_owned(),
        account_id: account.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, connection, input, at("2026-03-02"))
        .await
        .unwrap();
}

async fn connected(bank: &FakeBank, sync: &Arc<BankSync>) -> String {
    let made = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    made.unwrap().id
}

/// Two purchases that add up to -17.34, the older one on the fifth of March.
fn purchases() -> Vec<Value> {
    vec![
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", "2026-03-07", "-5.00", "Lantern Coffee"),
    ]
}

fn checking(balance: &str, transactions: Vec<Value>) -> Value {
    bank_account("ACT-1", "Everyday Checking", balance, transactions)
}

async fn synced(sync: &Arc<BankSync>, connection: &str, day: &str) -> SyncSummary {
    sync.sync_connection(connection, at(day)).await.unwrap()
}

#[tokio::test]
async fn starting_first_sync_brings_checking_credit_and_savings_to_the_bank() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, false);
    open(&home, CREDIT, false, 0).await;
    open(&home, SAVINGS, true, 0).await;
    let id = connected(&bank, &sync).await;
    link(&sync, &id, "ACT-1", ACCOUNT).await;
    link(&sync, &id, "ACT-2", CREDIT).await;
    link(&sync, &id, "ACT-3", SAVINGS).await;
    // A card that owes 250.00 reports it negative, as its purchases are.
    let card = vec![
        bank_transaction("C-1", "2026-03-06", "-40.00", "Harbor Diner"),
        bank_transaction("C-2", "2026-03-08", "-10.00", "Fernhill Market"),
    ];
    bank.set_accounts(vec![
        checking("1204.50", purchases()),
        bank_account("ACT-2", "Harbor Card", "-250.00", card),
        bank_account("ACT-3", "Rainy Day", "3000.00", Vec::new()),
    ]);

    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!(first.added.len(), 4, "{first:?}");
    assert_eq!(first.starting_balances.len(), 3, "{first:?}");
    assert!(first.notices.is_empty(), "{first:?}");
    for (account, balance) in [(ACCOUNT, 120_450), (CREDIT, -25_000), (SAVINGS, 300_000)] {
        assert_eq!(home.cleared_balance(account).await, balance, "{account}");
    }

    let rows = home.starting_balances().await;
    let of = |account: &str| {
        let mut found = rows
            .iter()
            .filter(|row| row.account.as_deref() == Some(account));
        let row = found.next().unwrap();
        assert!(found.next().is_none(), "{account} has two");
        assert!(row.cleared && row.payee.is_some() && row.imported_id.is_none());
        (row.amount, row.date.to_string(), row.category.is_some())
    };
    // The day before the oldest import, in the income category; off budget has no category
    // and, with nothing imported, the link's start.
    assert_eq!(of(ACCOUNT), (122_184, "2026-03-04".to_owned(), true));
    assert_eq!(of(CREDIT), (-20_000, "2026-03-05".to_owned(), true));
    assert_eq!(of(SAVINGS), (300_000, "2026-03-01".to_owned(), false));
    assert_eq!(rows[0].payee, rows[1].payee);

    // Once only: a bank that says something else later is a difference, not a second one.
    bank.set_accounts(vec![
        checking("1300.00", purchases()),
        bank_account("ACT-3", "Rainy Day", "3100.00", Vec::new()),
    ]);
    let again = synced(&sync, &id, "2026-03-11").await;
    assert!(again.starting_balances.is_empty(), "{again:?}");
    assert_eq!(home.starting_balances().await, rows);

    // A link made again finds the starting balance of the first one and adds none.
    sync.unlink_account(FILE, &id, "ACT-1").await.unwrap();
    link(&sync, &id, "ACT-1", ACCOUNT).await;
    let relinked = synced(&sync, &id, "2026-03-12").await;
    assert_eq!(relinked.starting_balances.len(), 1, "{relinked:?}");
    assert_eq!(relinked.starting_balances[0].transaction, None);
    assert_eq!(home.starting_balances().await, rows);
}

/// Puts a link back to how one synced before starting balances existed left it.
async fn forget_starting_balance(home: &Home) {
    for row in home.starting_balances().await {
        home.delete(&row.id, at("2026-03-10")).await;
    }
    let link = bank_account_link::Entity::find().one(&home.db).await;
    let mut row = link.unwrap().unwrap().into_active_model();
    row.starting_balance_at = Set(None);
    row.update(&home.db).await.unwrap();
}

#[tokio::test]
async fn starting_a_link_synced_before_is_settled_once_at_its_next_sync() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, false);
    let id = connected(&bank, &sync).await;
    link(&sync, &id, "ACT-1", ACCOUNT).await;
    bank.set_accounts(vec![checking("1204.50", purchases())]);
    synced(&sync, &id, "2026-03-10").await;
    forget_starting_balance(&home).await;
    assert_eq!(home.cleared_balance(ACCOUNT).await, -1734);

    // The next sync brings one more purchase and the balance after it.
    let mut rows = purchases();
    rows.push(bank_transaction(
        "T-3",
        "2026-03-11",
        "-20.00",
        "Harbor Vet",
    ));
    bank.set_accounts(vec![checking("1184.50", rows)]);
    let next = synced(&sync, &id, "2026-03-12").await;
    assert_eq!(next.added.len(), 1, "{next:?}");
    assert_eq!(next.starting_balances.len(), 1, "{next:?}");
    assert_eq!(next.starting_balances[0].amount, 122_184);
    assert_eq!(home.cleared_balance(ACCOUNT).await, 118_450);
    let rows = home.starting_balances().await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].date.to_string(), "2026-03-04");
    assert_eq!(
        Some(&rows[0].id),
        next.starting_balances[0].transaction.as_ref()
    );

    let again = synced(&sync, &id, "2026-03-13").await;
    assert!(again.starting_balances.is_empty(), "{again:?}");
    assert_eq!(home.starting_balances().await, rows);
    assert_eq!(home.cleared_balance(ACCOUNT).await, 118_450);
}

#[tokio::test]
async fn starting_an_account_with_its_own_starting_balance_gets_none_and_the_gap_is_said() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, false);
    // A person typed 500.00 when opening it; the bank's figures put it at 492.34.
    open(&home, WALLET, false, 50_000).await;
    let entered = home.starting_balances().await;
    let id = connected(&bank, &sync).await;
    link(&sync, &id, "ACT-1", WALLET).await;
    let purchase = bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery");
    bank.set_accounts(vec![checking("480.00", vec![purchase])]);

    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!(first.added.len(), 1, "{first:?}");
    let [settled] = first.starting_balances.as_slice() else {
        panic!("one account settled, got {first:?}");
    };
    assert_eq!((settled.transaction.as_ref(), settled.amount), (None, -766));
    assert_eq!(first.notices.len(), 1, "{first:?}");
    assert!(first.notices[0].contains("-7.66"), "{first:?}");
    assert_eq!(home.starting_balances().await, entered);
    assert_eq!(home.cleared_balance(WALLET).await, 48_766);
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.links[0].last_balance, Some(48_000));

    // The figure is said once, at the sync that looked; after it, only that the two differ.
    let again = synced(&sync, &id, "2026-03-11").await;
    assert!(again.starting_balances.is_empty(), "{again:?}");
    let [standing] = again.notices.as_slice() else {
        panic!("one notice, got {again:?}");
    };
    assert!(standing.contains("still differs") && !standing.contains("7.66"));
    assert_eq!(home.starting_balances().await, entered);
}

#[tokio::test]
async fn starting_pending_rows_stay_outside_the_posted_balance() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, true);
    let id = connected(&bank, &sync).await;
    link(&sync, &id, "ACT-1", ACCOUNT).await;
    // The bank's balance is what has posted: the dinner it only holds is not in it.
    let posted = bank_transaction("T-1", "2026-03-04", "-20.00", "Pelican Grocery");
    let mut hold = bank_transaction("T-2", "2026-03-05", "-40.00", "Harbor Diner");
    hold["pending"] = Value::Bool(true);
    bank.set_accounts(vec![checking("100.00", vec![posted.clone(), hold])]);

    let first = synced(&sync, &id, "2026-03-06").await;
    assert_eq!(first.added.len(), 2, "{first:?}");
    assert_eq!(first.starting_balances[0].amount, 12_000);
    assert_eq!(home.cleared_balance(ACCOUNT).await, 10_000);
    let held = home.transactions().await;
    assert!(held.iter().any(|row| !row.cleared && row.amount == -4000));

    // It posts with the tip, and the bank's balance takes it: they still agree.
    let dinner = bank_transaction("T-2", "2026-03-05", "-48.00", "Harbor Diner");
    bank.set_accounts(vec![checking("52.00", vec![posted, dinner])]);
    let again = synced(&sync, &id, "2026-03-08").await;
    assert!(again.starting_balances.is_empty(), "{again:?}");
    assert_eq!(home.cleared_balance(ACCOUNT).await, 5200);
    assert_eq!(home.starting_balances().await.len(), 1);
}

#[tokio::test]
async fn starting_a_link_moved_to_another_account_settles_that_account_too() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, false);
    open(&home, WALLET, false, 0).await;
    let id = connected(&bank, &sync).await;
    link(&sync, &id, "ACT-1", ACCOUNT).await;
    bank.set_accounts(vec![checking("1204.50", purchases())]);
    synced(&sync, &id, "2026-03-10").await;

    link(&sync, &id, "ACT-1", WALLET).await;
    let moved = synced(&sync, &id, "2026-03-11").await;
    assert_eq!(moved.added.len(), 2, "{moved:?}");
    assert_eq!(moved.starting_balances.len(), 1, "{moved:?}");
    assert_eq!(moved.starting_balances[0].account_id, WALLET);
    assert_eq!(home.cleared_balance(WALLET).await, 120_450);
    assert_eq!(home.cleared_balance(ACCOUNT).await, 120_450);
    assert_eq!(home.starting_balances().await.len(), 2);
}
