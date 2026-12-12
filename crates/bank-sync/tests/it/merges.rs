//! Bank sync and the merge path: a first match is a recorded merge, and a sync over a window
//! it has seen neither brings an absorbed row back nor merges a pair that was split apart.
//! Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, Home, at, bank_account, bank_transaction,
};
use fgbudget_file_store::FileId;
use fgbudget_merge::{DistinctPairs, MergedBy, merge_transactions, split_apart, summaries};
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, now_of};
use serde_json::Value;

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (db, budgets) = (home.db.clone(), Arc::clone(&home.budgets));
    let http = reqwest::Client::new();
    BankSync::new(
        db,
        budgets,
        http,
        Limits::default(),
        key,
        Settings::default(),
    )
    .unwrap()
}

fn grocery() -> Vec<Value> {
    let row = bank_transaction("T-1", "2026-03-05", "-12.34", "Pelican Grocery");
    vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "1204.50",
        vec![row],
    )]
}

async fn linked(bank: &FakeBank, sync: &Arc<BankSync>) -> String {
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let connection = connection.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    let made = sync.link_account(FILE, &connection.id, link, at("2026-03-02"));
    made.await.unwrap();
    connection.id
}

#[tokio::test]
async fn merge_by_import_is_recorded_and_a_resync_after_split_apart_changes_nothing() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    let entered = home
        .enter("2026-03-04", -1234, Some("Pelican Grocery"), Some(FOOD))
        .await;
    bank.set_accounts(grocery());
    let first = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!((first.added.len(), first.updated), (0, 1), "{first:?}");

    // The bank's facts on the person's row: its id, its date, cleared.
    let kept = home.transaction(&entered).await.unwrap();
    assert_eq!(kept.date.to_string(), "2026-03-05");
    assert!(kept.imported_id.is_some() && kept.cleared);
    assert_eq!(kept.category.as_deref(), Some(FOOD));
    let found = summaries(&home.db, FILE).await.unwrap();
    assert_eq!(found.count(&entered, None), 1);

    let now = now_of(Tz::UTC, at("2026-03-11")).unwrap();
    let file = FileId::parse(FILE).unwrap();
    let apart = {
        let mut lease = home.budgets.lock(&file).await;
        let when = at("2026-03-11");
        split_apart(&home.db, &mut lease, &home.file, now, when, &entered, None).await
    };
    let apart = apart.unwrap();
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let back = home.transaction(&entered).await.unwrap();
    assert_eq!(back.date.to_string(), "2026-03-04");
    assert!(back.imported_id.is_none() && !back.cleared);
    let restored = home.transaction(&apart.restored_id).await.unwrap();
    assert!(restored.imported_id.is_some() && restored.amount == -1234);

    // The same window again: the bank's row is known by its id and the pair stays apart.
    let again = sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    // The restored row may take the payee the import gives it; nothing is added or merged.
    assert!(again.added.is_empty(), "{again:?}");
    assert!(again.near_misses.is_empty(), "{again:?}");
    assert_eq!(home.transactions().await.len(), 2);
    assert!(
        home.transaction(&entered)
            .await
            .unwrap()
            .imported_id
            .is_none()
    );
    let third = sync.sync_connection(&id, at("2026-03-13")).await.unwrap();
    assert_eq!((third.added.len(), third.updated), (0, 0), "{third:?}");
    assert!(third.near_misses.is_empty(), "{third:?}");
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(distinct.is_distinct(&entered, &apart.restored_id));
}

#[tokio::test]
async fn merge_absorbed_bank_row_is_not_recreated_by_an_overlapping_sync() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&bank, &sync).await;
    bank.set_accounts(grocery());
    let first = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let imported = first.added[0].clone();
    // Entered afterwards, on a phone, and merged by hand with the phone's row kept.
    let entered = home
        .enter("2026-03-10", -1234, Some("Pelican Grocery"), Some(FOOD))
        .await;
    let now = now_of(Tz::UTC, at("2026-03-11")).unwrap();
    let file = FileId::parse(FILE).unwrap();
    {
        let mut lease = home.budgets.lock(&file).await;
        let by = MergedBy::User(home.file.owner_id.clone());
        let pair = (entered.as_str(), imported.as_str());
        let when = at("2026-03-11");
        let merged = merge_transactions(&mut lease, &home.file, now, when, pair, &by);
        merged.await.unwrap();
    }
    assert_eq!(home.transactions().await.len(), 1);

    let again = sync.sync_connection(&id, at("2026-03-12")).await.unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert!(again.near_misses.is_empty(), "{again:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].id, entered);
    assert!(rows[0].imported_id.is_some());
}
