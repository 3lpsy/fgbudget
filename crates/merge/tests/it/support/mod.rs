//! A budget on a temporary directory and the merge calls under its lease, as a handler makes
//! them. Every payee and amount is invented.

use chrono::{DateTime, Utc};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, Home, at};
use fgbudget_changes::{
    NewTransaction, StoredTransaction, add_transactions, new_id, stored_transaction,
};
use fgbudget_file_store::FileId;
use fgbudget_merge::{
    Limits, MergeError, MergeSummaries, Merged, MergedBy, Offer, SplitApart, candidates,
    link_transfer, merge_incoming, merge_transactions, split_apart, summaries,
};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;
use fgbudget_writes::{Tz, apply_changes, now_of};

pub const WHEN: &str = "2026-03-10";

fn file_id() -> FileId {
    FileId::parse(FILE).unwrap()
}

/// A row a bank reported into `account`: booked, with an imported id, written at noon of
/// its own day.
pub async fn bank_row(
    home: &Home,
    account: &str,
    day: &str,
    amount: i64,
    imported: &str,
) -> String {
    bank_row_at(home, account, (day, at(day)), amount, imported).await
}

/// A bank row dated `day` that reaches the budget at `when`: the budget's clock only moves
/// forward, so a row that arrives after later writes is written at their time.
pub async fn bank_row_at(
    home: &Home,
    account: &str,
    (day, when): (&str, DateTime<Utc>),
    amount: i64,
    imported: &str,
) -> String {
    let now = now_of(Tz::UTC, when).unwrap();
    let new = NewTransaction {
        schedule: None,
        id: new_id(),
        account: account.to_owned(),
        date: day.parse().unwrap(),
        amount,
        payee: None,
        category: None,
        notes: None,
        cleared: true,
        imported_id: Some(imported.to_owned()),
        imported_payee: Some("LANTERN CAFE 0042".to_owned()),
        parts: Vec::new(),
    };
    let mut lease = home.budgets.lock(&file_id()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    let changes = add_transactions(budget.db(), now, std::slice::from_ref(&new))
        .await
        .unwrap();
    apply_changes(&mut lease, &home.file, &changes, now.millis)
        .await
        .unwrap();
    new.id
}

pub async fn checking_row(home: &Home, day: &str, amount: i64, imported: &str) -> String {
    bank_row(home, ACCOUNT, day, amount, imported).await
}

pub async fn merge(home: &Home, kept: &str, absorbed: &str) -> Result<Merged, MergeError> {
    merge_at(home, kept, absorbed, at(WHEN)).await
}

pub async fn merge_at(
    home: &Home,
    kept: &str,
    absorbed: &str,
    when: DateTime<Utc>,
) -> Result<Merged, MergeError> {
    let now = now_of(Tz::UTC, when).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    let by = MergedBy::User(home.file.owner_id.clone());
    let pair = (kept, absorbed);
    merge_transactions(&mut lease, &home.file, now, when, pair, &by).await
}

/// Links two rows as one transfer, as a person does through the API.
pub async fn link(home: &Home, first: &str, second: &str) -> Result<Merged, MergeError> {
    let when = at(WHEN);
    let now = now_of(Tz::UTC, when).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    let by = MergedBy::User(home.file.owner_id.clone());
    let (file, limits) = (&home.file, Limits::default());
    link_transfer(&mut lease, file, (now, when), (first, second), &by, &limits).await
}

pub async fn incoming(
    home: &Home,
    kept: &str,
    row: StoredTransaction,
) -> Result<Merged, MergeError> {
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    merge_incoming(&home.db, &mut lease, &home.file, now, at(WHEN), kept, row).await
}

pub async fn split(home: &Home, id: &str) -> Result<SplitApart, MergeError> {
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    split_apart(&home.db, &mut lease, &home.file, now, at(WHEN), id, None).await
}

/// The row as stored, deleted or not.
pub async fn stored(home: &Home, id: &str) -> Option<StoredTransaction> {
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    stored_transaction(budget.db(), id).await.unwrap()
}

pub async fn offers(home: &Home, id: &str) -> Vec<Offer> {
    let now = now_of(Tz::UTC, at(WHEN)).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    candidates(&home.db, budget.db(), FILE, id, &Limits::default())
        .await
        .unwrap()
}

pub async fn counts(home: &Home) -> MergeSummaries {
    summaries(&home.db, FILE).await.unwrap()
}

/// Writes columns of one transaction as a client's messages would, deleted row or not.
pub async fn client_writes(home: &Home, id: &str, columns: &[(&str, Value)]) {
    let change = Change::Update {
        table: "transactions".to_owned(),
        id: id.to_owned(),
        columns: columns
            .iter()
            .map(|(column, value)| ((*column).to_owned(), value.clone()))
            .collect(),
    };
    home.apply(&[change], at(WHEN)).await;
}

pub async fn split_at(
    home: &Home,
    id: &str,
    when: DateTime<Utc>,
) -> Result<SplitApart, MergeError> {
    let now = now_of(Tz::UTC, when).unwrap();
    let mut lease = home.budgets.lock(&file_id()).await;
    split_apart(&home.db, &mut lease, &home.file, now, when, id, None).await
}
