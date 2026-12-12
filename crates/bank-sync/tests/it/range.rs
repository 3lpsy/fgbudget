//! Sync range and Export range against a fake bridge on loopback and a budget on a temporary
//! data directory. Every bank, payee and amount is invented.

use std::sync::Arc;

use chrono::NaiveDate;
use fgbudget_bank_sync::{
    BankSync, BankSyncError, LinkInput, RangeInput, SealKey, Settings, SkipReason,
};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, Home, at, bank_account, bank_transaction,
};
use fgbudget_simplefin::Limits;
use serde_json::{Value, json};

/// A service whose reads split into windows of `range_days`, three at most, `daily` a day,
/// and that imports posted rows only.
fn service(home: &Home, range_days: u32, daily: u32) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let limits = Limits {
        max_range_days: range_days,
        max_windows: 3,
        ..Limits::default()
    };
    let settings = Settings {
        max_daily_requests: daily,
        // A server set to import posted rows only: a read says so and counts what it left out.
        include_pending: false,
        ..Settings::default()
    };
    let http = reqwest::Client::new();
    let budgets = Arc::clone(&home.budgets);
    BankSync::new(home.db.clone(), budgets, http, limits, key, settings).unwrap()
}

fn checking(transactions: Vec<Value>) -> Vec<Value> {
    let account = bank_account("ACT-1", "Everyday Checking", "1204.50", transactions);
    vec![account]
}

fn day(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

fn days(from: &str, to: &str) -> RangeInput {
    RangeInput {
        from: day(from),
        to: day(to),
        account_ids: None,
    }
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
        sync_start: Some(day("2026-03-01")),
    };
    sync.link_account(FILE, &connection.id, link, at("2026-03-02"))
        .await
        .unwrap();
    connection.id
}

fn two_rows() -> Vec<Value> {
    vec![
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", "2026-03-07", "-5.00", "Lantern Coffee"),
    ]
}

fn three_rows() -> Vec<Value> {
    let mut rows = two_rows();
    rows.push(bank_transaction(
        "T-3",
        "2026-03-06",
        "-7.00",
        "Heron Hardware",
    ));
    rows
}

#[tokio::test]
async fn range_sync_adds_the_missing_row_and_leaves_known_ones_and_the_schedule_alone() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(two_rows()));
    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let (rows, openings) = (home.transactions().await, home.starting_balances().await);

    // A row the bank dated between the two, which no sync brought.
    bank.set_accounts(checking(three_rows()));
    let range = days("2026-03-05", "2026-03-07");
    let ranged = sync.sync_range(FILE, &id, range, at("2026-03-12")).await;
    let ranged = ranged.unwrap();

    let summary = &ranged.summary;
    assert_eq!(summary.added.len(), 1, "{summary:?}");
    assert_eq!(
        (summary.updated, summary.unchanged, summary.skipped),
        (0, 2, 0)
    );
    let account = &summary.accounts[0];
    assert_eq!((account.account_id.as_str(), account.added), (ACCOUNT, 1));
    assert_eq!((account.unchanged, account.is_imported), (2, true));
    let returned = &ranged.returned[0];
    assert_eq!((returned.posted, returned.pending), (3, 0));
    assert_eq!(returned.oldest, Some(day("2026-03-05")));
    assert_eq!(returned.newest, Some(day("2026-03-07")));
    assert_eq!(home.transactions().await.len(), rows.len() + 1);
    assert_eq!(home.starting_balances().await, openings);

    // Exactly the days asked for, the end exclusive, the linked account alone, no pending.
    let query = bank.queries().pop().unwrap();
    let dates = "start-date=1772668800&end-date=1772928000";
    assert!(query.contains(dates), "{query}");
    assert!(query.contains("account=ACT-1"), "{query}");
    assert!(!query.contains("pending"), "{query}");

    // The scheduled sync's own marks stay where its last run left them.
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.last_sync_at, Some(at("2026-03-10")));
    assert_eq!(view.links[0].last_balance_at, Some(at("2026-03-10")));
}

#[tokio::test]
async fn range_sync_merges_a_row_entered_by_hand_meanwhile() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    // Entered by hand on the day, before any sync knew of the purchase.
    let entered = home
        .enter("2026-03-06", -700, Some("Heron Hardware"), Some(FOOD))
        .await;
    bank.set_accounts(checking(two_rows()));
    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert!(
        home.transaction(&entered)
            .await
            .unwrap()
            .imported_id
            .is_none()
    );
    let before = home.transactions().await.len();

    bank.set_accounts(checking(three_rows()));
    let range = days("2026-03-05", "2026-03-07");
    let ranged = sync.sync_range(FILE, &id, range, at("2026-03-12")).await;
    let summary = ranged.unwrap().summary;

    assert!(summary.added.is_empty(), "{summary:?}");
    assert_eq!(summary.updated, 1, "{summary:?}");
    assert_eq!(home.transactions().await.len(), before);
    let merged = home.transaction(&entered).await.unwrap();
    assert!(merged.imported_id.is_some());
}

#[tokio::test]
async fn range_sync_says_why_rows_were_left_out() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    let hold = json!({
        "id": "T-9", "posted": 0, "transacted_at": at("2026-03-06").timestamp(),
        "amount": "-3.00", "description": "HOLD", "pending": true,
    });
    bank.set_accounts(checking(vec![
        bank_transaction("T-0", "2026-02-20", "-9.00", "Marsh Books"),
        bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery"),
        hold,
    ]));

    let range = days("2026-02-15", "2026-03-07");
    let ranged = sync.sync_range(FILE, &id, range, at("2026-03-10")).await;
    let ranged = ranged.unwrap();

    let account = &ranged.summary.accounts[0];
    assert_eq!((account.added, account.skipped), (1, 2), "{account:?}");
    let why: Vec<(SkipReason, u32)> = account.skips.iter().collect();
    assert_eq!(
        why,
        [(SkipReason::Pending, 1), (SkipReason::BeforeStart, 1)]
    );
    let returned = &ranged.returned[0];
    assert_eq!((returned.posted, returned.pending), (2, 1));
    // A range sync brings rows only: the account gets no starting balance from it.
    assert!(home.starting_balances().await.is_empty());
}

#[tokio::test]
async fn range_reads_are_counted_and_refused_past_the_daily_limit_or_the_longest_span() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // Three a day, the claim that linked the bank a week before them; 30 days a request,
    // three at most.
    let sync = service(&home, 30, 3);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(two_rows()));
    let now = at("2026-03-10");
    let used = async || sync.request_usage(&id, now).await.unwrap().count;

    let ten = days("2026-03-01", "2026-03-10");
    sync.sync_range(FILE, &id, ten.clone(), now).await.unwrap();
    assert_eq!(used().await, 1);
    sync.export_range(FILE, &id, ten, None, now).await.unwrap();
    assert_eq!((used().await, bank.queries().len()), (2, 2));

    // Fifty days are two requests and one is left: nothing is sent and nothing is counted.
    let fifty = days("2026-01-20", "2026-03-10");
    let refused = sync.sync_range(FILE, &id, fifty.clone(), now).await;
    let is_limit = matches!(refused, Err(BankSyncError::RequestLimit { .. }));
    assert!(is_limit, "{refused:?}");
    let refused = sync.export_range(FILE, &id, fifty, None, now).await;
    let is_limit = matches!(refused, Err(BankSyncError::RequestLimit { .. }));
    assert!(is_limit, "{refused:?}");
    assert_eq!((used().await, bank.queries().len()), (2, 2));

    // Ninety-one days are more than three requests of thirty may cover.
    let long = days("2025-12-10", "2026-03-10");
    let long = sync.export_range(FILE, &id, long, None, now).await;
    let is_long = matches!(long, Err(BankSyncError::RangeTooLong { max_days: 90 }));
    assert!(is_long, "{long:?}");
    assert_eq!(used().await, 2);
}

#[tokio::test]
async fn range_export_answers_the_bridges_rows_and_writes_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(two_rows()));
    let now = at("2026-03-10");
    let range = days("2026-03-05", "2026-03-07");

    let export = sync.export_range(FILE, &id, range.clone(), None, now).await;
    let export = export.unwrap();
    assert!(!export.include_pending);
    assert!(!bank.queries().pop().unwrap().contains("pending"));
    assert_eq!(export.csv.lines().count(), 3, "{}", export.csv);
    let row = ",T-1,1772712000,2026-03-05,";
    assert!(export.csv.contains(row), "{}", export.csv);
    let returned = &export.returned[0];
    assert_eq!((returned.posted, returned.pending), (2, 0));

    // Pending for this read alone, whatever the server imports.
    let export = sync.export_range(FILE, &id, range, Some(true), now).await;
    assert!(export.unwrap().include_pending);
    assert!(bank.queries().pop().unwrap().contains("pending=1"));

    assert!(home.transactions().await.is_empty());
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.last_sync_at, None);
    assert_eq!(view.links[0].last_balance_at, None);
}

#[tokio::test]
async fn range_is_for_the_files_own_connection_and_its_linked_accounts() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(checking(two_rows()));
    let now = at("2026-03-10");
    let range = days("2026-03-05", "2026-03-07");

    let other = sync.sync_range("file-other", &id, range.clone(), now).await;
    assert!(
        matches!(other, Err(BankSyncError::NotFound(_))),
        "{other:?}"
    );
    let other = sync.export_range("file-other", &id, range.clone(), None, now);
    let other = other.await;
    assert!(
        matches!(other, Err(BankSyncError::NotFound(_))),
        "{other:?}"
    );

    let stranger = RangeInput {
        account_ids: Some(vec!["not-linked".to_owned()]),
        ..range.clone()
    };
    let refused = sync.sync_range(FILE, &id, stranger, now).await;
    assert!(
        matches!(refused, Err(BankSyncError::Invalid(_))),
        "{refused:?}"
    );
    let backwards = days("2026-03-07", "2026-03-05");
    let refused = sync.sync_range(FILE, &id, backwards, now).await;
    assert!(
        matches!(refused, Err(BankSyncError::Invalid(_))),
        "{refused:?}"
    );
    assert!(bank.queries().is_empty(), "nothing refused was sent");

    let chosen = RangeInput {
        account_ids: Some(vec![ACCOUNT.to_owned()]),
        ..range
    };
    let ranged = sync.sync_range(FILE, &id, chosen, now).await.unwrap();
    assert_eq!(ranged.summary.added.len(), 2);
}
