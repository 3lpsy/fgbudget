//! Readers of one budget beside each other, what still makes them wait, and a download
//! packed by two readers at once.

use std::time::Duration;

use crate::support::{NOW, account, home, uploaded};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::RegistryError;
use fgbudget_queries::set_file_deleted;
use tokio::time::timeout;

#[tokio::test]
async fn readers_of_an_open_current_budget_hold_it_together() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    registry.lock(&id).await.budget(&file, NOW).await.unwrap();

    let mut first = registry.read(&id).await;
    first.budget(&file, NOW).await.unwrap();
    // A zero timeout polls once: the second reader gets the file while the first holds it.
    let second = timeout(Duration::ZERO, registry.read(&id)).await;
    let mut second = second.expect("a reader waited for another reader");
    second.budget(&file, NOW).await.unwrap();
    assert!(first.is_shared() && second.is_shared());
    assert_eq!(registry.queued(&id), 2);
    drop((first, second));
    assert_eq!(registry.open_count(), 1);
}

#[tokio::test]
async fn a_writer_waits_for_the_readers_and_a_reader_behind_the_writer_waits_for_it() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    registry.lock(&id).await.budget(&file, NOW).await.unwrap();

    let reader = registry.read(&id).await;
    let writer = registry.lock(&id);
    tokio::pin!(writer);
    assert!(timeout(Duration::ZERO, writer.as_mut()).await.is_err());
    // In line behind the writer, so readers cannot keep it out for ever.
    let late = registry.read(&id);
    tokio::pin!(late);
    assert!(timeout(Duration::ZERO, late.as_mut()).await.is_err());
    drop(reader);
    let mut lease = writer.await;
    assert!(timeout(Duration::ZERO, late.as_mut()).await.is_err());
    lease
        .emit(&file, &[account("account-1")], NOW)
        .await
        .unwrap();
    drop(lease);
    let mut late = late.await;
    late.budget(&file, NOW).await.unwrap();
    assert!(late.is_shared());
}

#[tokio::test]
async fn the_first_reader_of_a_closed_budget_opens_it_alone_and_the_next_shares_it() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    assert_eq!(registry.open_count(), 0);

    let mut opener = registry.read(&id).await;
    opener.budget(&file, NOW).await.unwrap();
    assert!(!opener.is_shared());
    assert_eq!(registry.open_count(), 1);
    // Taken alone, it keeps the next reader out until it is done.
    let next = registry.read(&id);
    tokio::pin!(next);
    assert!(timeout(Duration::ZERO, next.as_mut()).await.is_err());
    drop(opener);
    let mut next = next.await;
    next.budget(&file, NOW).await.unwrap();
    assert!(next.is_shared());
}

#[tokio::test]
async fn a_reader_that_must_open_a_budget_deleted_meanwhile_is_refused() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();

    let mut reader = registry.read(&id).await;
    // The row as a delete that took the file before this reader did would leave it.
    set_file_deleted(&db, "file-1").await.unwrap();
    let refused = reader.budget(&file, NOW).await;
    assert!(
        matches!(refused, Err(RegistryError::Deleted)),
        "{:?}",
        refused.err()
    );
    assert_eq!(registry.open_count(), 0);
}

#[tokio::test]
async fn two_readers_pack_a_download_at_once_and_leave_the_scratch_area_empty() {
    let (data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    // A change the stored blob lacks, so a download packs the copy.
    let mut lease = registry.lock(&id).await;
    lease
        .emit(&file, &[account("account-1")], NOW)
        .await
        .unwrap();
    let alone = lease.download(&file, NOW).await.unwrap().unwrap();
    drop(lease);

    let (mut first, mut second) = (registry.read(&id).await, registry.read(&id).await);
    let (one, two) = tokio::join!(first.download(&file, NOW), second.download(&file, NOW));
    let (one, two) = (one.unwrap().unwrap(), two.unwrap().unwrap());
    assert!(first.is_shared() && second.is_shared());
    // The same copy packed three times: the zip's times differ, never its length.
    assert_eq!((one.len(), two.len()), (alone.len(), alone.len()));
    let scratch = data.path().join("budgets/file-1/scratch");
    assert_eq!(std::fs::read_dir(scratch).unwrap().count(), 0);
}
