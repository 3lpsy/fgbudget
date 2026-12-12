//! The registry against real budget files: lazy open, the capacity, and the server's own
//! change reaching the group log.

use std::time::Duration;

use crate::support::{NOW, account, blob, home, uploaded};
use fgbudget_actual_orm::account::Entity as Accounts;
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::{Registry, RegistryError};
use fgbudget_orm::live_copy;
use fgbudget_orm::user::Role;
use fgbudget_queries::{
    LogEntry, NewUser, append_sync_messages, clear_file_group, delete_sync_group, find_file,
    insert_user, sync_log, update_uploaded_file,
};
use fgbudget_sync_core::{Change, Message};
use fgbudget_sync_proto::{Message as ProtoMessage, encode};
use fgbudget_sync_values::Value;
use fgbudget_trace_context::count_statements;
use sea_orm::EntityTrait;

fn renamed(id: &str, name: &str) -> Change {
    Change::Update {
        table: "accounts".to_owned(),
        id: id.to_owned(),
        columns: vec![("name".to_owned(), Value::String(name.to_owned()))],
    }
}

#[tokio::test]
async fn budgets_open_lazily_stay_within_the_capacity_and_log_what_the_server_changes() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "ada".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let registry = Registry::new(data.path(), db.clone()).with_capacity(1);
    let first = uploaded(&registry, &db, &owner.id, "file-1").await;
    let second = uploaded(&registry, &db, &owner.id, "file-2").await;
    assert_eq!(registry.open_count(), 0);

    let first_id = FileId::parse("file-1").unwrap();
    let second_id = FileId::parse("file-2").unwrap();
    {
        let mut lease = registry.lock(&first_id).await;
        let emitted = lease.emit(&first, &[account("account-1")], NOW).await;
        assert_eq!(emitted.unwrap().len(), 2);
    }
    assert_eq!(registry.open_count(), 1);
    // Opening a second budget closes the idle first one.
    {
        let mut lease = registry.lock(&second_id).await;
        lease.budget(&second, NOW).await.unwrap();
    }
    assert_eq!(registry.open_count(), 1);
    assert_eq!(sync_log(&db, "group-file-1").await.unwrap().len(), 2);
    assert!(sync_log(&db, "group-file-2").await.unwrap().is_empty());

    // The first reopens with its change in place: the same row cannot be inserted twice.
    let mut lease = registry.lock(&first_id).await;
    let again = lease
        .emit(&first, &[account("account-1")], NOW + 1000)
        .await;
    assert!(matches!(again, Err(RegistryError::Sync(_))), "{again:?}");
    let other = lease
        .emit(&first, &[account("account-2")], NOW + 2000)
        .await;
    assert_eq!(other.unwrap().len(), 2);

    // A reset file has no live copy to open.
    let mut reset = first.clone();
    reset.group_id = None;
    let refused = lease.budget(&reset, NOW).await;
    assert!(matches!(refused, Err(RegistryError::NeedsUpload)));
}

#[tokio::test]
async fn a_reopened_copy_replays_the_log_only_when_it_may_be_behind() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "ada".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let registry = Registry::new(data.path(), db.clone());
    let file = uploaded(&registry, &db, &owner.id, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    let gap = || async {
        let row = live_copy::Entity::find_by_id("file-1").one(&db).await;
        row.unwrap().unwrap().log_gap
    };
    let installed = gap().await;
    assert!(installed.is_some());

    // The server's own changes reach the copy and the log together: the gap stays.
    let mut lease = registry.lock(&id).await;
    let changes = [account("account-1"), account("account-2")];
    lease.emit(&file, &changes, NOW).await.unwrap();
    lease.close().await;
    let (_, reopened) = count_statements(lease.budget(&file, NOW + 1000)).await;
    assert_eq!(gap().await, installed);

    // A message only the log holds changes the log's root: the next open applies the log.
    let stamp = "2026-03-05T14:22:00.000Z-0000-aaaa1111bbbb2222";
    let message = ProtoMessage {
        dataset: "accounts".to_owned(),
        row: "account-3".to_owned(),
        column: "name".to_owned(),
        value: "S:Cash".to_owned(),
    };
    let entry = LogEntry {
        timestamp: stamp.to_owned(),
        content: encode(&message),
    };
    append_sync_messages(&db, "group-file-1", &[entry])
        .await
        .unwrap();
    lease.close().await;
    let (budget, caught_up) = count_statements(lease.budget(&file, NOW + 2000)).await;
    let names = Accounts::find().all(budget.unwrap().db()).await;
    assert_eq!(names.unwrap().len(), 3);
    assert_eq!(gap().await, installed);
    assert!(
        reopened.count < caught_up.count,
        "{reopened:?} {caught_up:?}"
    );

    // Caught up, it is taken as it is again.
    lease.close().await;
    let (_, again) = count_statements(lease.budget(&file, NOW + 3000)).await;
    assert_eq!(again.count, reopened.count);
}

#[tokio::test]
async fn a_budget_nobody_uses_is_closed_after_the_idle_time_and_opens_again() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "ada".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let kept = Registry::new(data.path(), db.clone());
    let file = uploaded(&kept, &db, &owner.id, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    kept.lock(&id).await.budget(&file, NOW).await.unwrap();
    // No idle time: an open budget stays open.
    assert_eq!((kept.close_unused().await, kept.open_count()), (0, 1));
    kept.lock(&id).await.close().await;

    let registry = Registry::new(data.path(), db.clone()).with_idle_close(Some(Duration::ZERO));
    let mut lease = registry.lock(&id).await;
    lease.budget(&file, NOW).await.unwrap();
    // Held, it is in use however long ago it was locked.
    assert_eq!(registry.close_unused().await, 0);
    drop(lease);
    assert_eq!(
        (registry.close_unused().await, registry.open_count()),
        (1, 0)
    );
    registry.lock(&id).await.budget(&file, NOW).await.unwrap();
    assert_eq!(registry.open_count(), 1);
}

#[tokio::test]
async fn what_was_worked_out_from_a_budget_is_forgotten_when_it_changes() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "ada".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let registry = Registry::new(data.path(), db.clone());
    let file = uploaded(&registry, &db, &owner.id, "file-1").await;
    let mut lease = registry.lock(&FileId::parse("file-1").unwrap()).await;

    let memo = lease.memo(&file, NOW).await.unwrap();
    assert_eq!(*memo.put("accounts".to_owned(), 0_i64), 0);
    assert_eq!(memo.get::<i64>("accounts").as_deref(), Some(&0));
    // An answer of another type under the same key is not this one.
    assert!(memo.get::<String>("accounts").is_none());

    lease
        .emit(&file, &[account("account-1")], NOW)
        .await
        .unwrap();
    assert!(memo.get::<i64>("accounts").is_none());
    // A write that fails forgets as well, and so does a reopened budget.
    memo.put("accounts".to_owned(), 1_i64);
    let again = lease.emit(&file, &[account("account-1")], NOW + 1000).await;
    assert!(again.is_err());
    assert!(memo.get::<i64>("accounts").is_none());
    let reopened = lease.memo(&file, NOW + 2000).await.unwrap();
    assert!(reopened.get::<i64>("accounts").is_none());
}

#[tokio::test]
async fn a_row_read_before_a_reset_and_a_new_upload_writes_to_the_group_the_file_has_now() {
    let (data, db, registry, owner) = home().await;
    // Read before the lease was taken, as a service reads it: the group is the first one.
    let stale = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    let mut lease = registry.lock(&id).await;

    // A reset got the lease first.
    clear_file_group(&db, "file-1").await.unwrap();
    delete_sync_group(&db, "group-file-1").await.unwrap();
    lease.discard_live().await.unwrap();
    let after_reset = lease.emit(&stale, &[account("account-1")], NOW).await;
    assert!(
        matches!(after_reset, Err(RegistryError::NeedsUpload)),
        "{after_reset:?}"
    );
    assert!(sync_log(&db, "group-file-1").await.unwrap().is_empty());

    // Then an upload, which starts a new group.
    let zip = blob(data.path(), "again").await;
    let row = find_file(&db, "file-1").await.unwrap().unwrap();
    let group = Some("group-new".to_owned());
    update_uploaded_file(&db, row, "Invented".to_owned(), Some(2), group)
        .await
        .unwrap();
    let staged = lease.stage(&zip).await.unwrap();
    lease.store_blob(&zip).await.unwrap();
    lease.install(staged, "group-new", NOW).await.unwrap();

    let emitted = lease
        .emit(&stale, &[account("account-2")], NOW + 2000)
        .await;
    assert_eq!(emitted.unwrap().len(), 2);
    assert_eq!(sync_log(&db, "group-new").await.unwrap().len(), 2);
    assert!(sync_log(&db, "group-file-1").await.unwrap().is_empty());
}

#[tokio::test]
async fn a_change_that_a_later_write_of_a_peer_overrides_is_refused_and_not_logged() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    let mut lease = registry.lock(&id).await;
    let made = lease.emit(&file, &[account("account-1")], NOW).await;
    assert_eq!(made.unwrap().len(), 2);

    // A device an hour ahead renames the account: past the drift limit, so the server's
    // clock does not follow it and stays behind this write.
    let ahead = Message {
        timestamp: "2026-03-05T15:22:07.123Z-0000-b1b2c3d4e5f60718"
            .parse()
            .unwrap(),
        dataset: "accounts".to_owned(),
        row: "account-1".to_owned(),
        column: "name".to_owned(),
        value: Value::String("From the future".to_owned()),
    };
    let envelope = ahead.to_envelope().unwrap();
    let entry = LogEntry {
        timestamp: envelope.timestamp,
        content: envelope.content,
    };
    append_sync_messages(&db, "group-file-1", &[entry])
        .await
        .unwrap();
    let applied = lease.apply(&file, &[ahead], NOW + 1000).await.unwrap();
    assert!(applied.clock_refused.is_some(), "{applied:?}");

    let change = renamed("account-1", "From the server");
    let refused = lease.emit(&file, &[change], NOW + 2000).await.unwrap_err();
    assert!(matches!(refused, RegistryError::Superseded), "{refused:?}");
    assert!(refused.clock_ahead().is_some());
    assert_eq!(sync_log(&db, "group-file-1").await.unwrap().len(), 3);

    // A cell the device did not write still takes the server's change.
    let other = Change::Update {
        table: "accounts".to_owned(),
        id: "account-1".to_owned(),
        columns: vec![("offbudget".to_owned(), Value::Number(1.0))],
    };
    let taken = lease.emit(&file, &[other], NOW + 3000).await;
    assert_eq!(taken.unwrap().len(), 1);
    assert_eq!(sync_log(&db, "group-file-1").await.unwrap().len(), 4);
}

#[tokio::test]
async fn a_budget_clock_past_the_drift_limit_refuses_a_change_with_a_reason_for_a_person() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    let mut lease = registry.lock(&id).await;
    let made = lease.emit(&file, &[account("account-1")], NOW).await;
    assert_eq!(made.unwrap().len(), 2);

    // The wall clock an hour back: the budget's clock is ahead by more than upstream allows.
    let earlier = NOW - 3_600_000;
    let change = renamed("account-1", "Too early");
    let refused = lease.emit(&file, &[change], earlier).await.unwrap_err();
    assert!(matches!(refused, RegistryError::Sync(_)), "{refused:?}");
    assert!(
        refused
            .clock_ahead()
            .is_some_and(|why| why.contains("clock"))
    );
    assert_eq!(sync_log(&db, "group-file-1").await.unwrap().len(), 2);

    // Within the limit the clock is used as it stands and the change is made.
    let change = renamed("account-1", "Near enough");
    let taken = lease.emit(&file, &[change], NOW - 60_000).await;
    assert_eq!(taken.unwrap().len(), 1);
}

#[tokio::test]
async fn a_log_that_grew_under_a_request_that_died_reaches_the_copy_at_its_next_use() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    {
        let mut lease = registry.lock(&id).await;
        let made = lease.emit(&file, &[account("account-1")], NOW).await;
        assert_eq!(made.unwrap().len(), 2);

        // A client's sync logs a new account, and the client hangs up before the apply.
        let synced = Message {
            timestamp: "2026-03-05T14:22:07.623Z-0000-b1b2c3d4e5f60718"
                .parse()
                .unwrap(),
            dataset: "accounts".to_owned(),
            row: "account-2".to_owned(),
            column: "name".to_owned(),
            value: Value::String("Logged, never applied".to_owned()),
        };
        let envelope = synced.to_envelope().unwrap();
        let entry = LogEntry {
            timestamp: envelope.timestamp,
            content: envelope.content,
        };
        lease.log_will_change().await;
        append_sync_messages(&db, "group-file-1", &[entry])
            .await
            .unwrap();
    }
    assert_eq!(registry.open_count(), 1);

    // The copy holds the row now: it cannot be inserted a second time.
    let mut lease = registry.lock(&id).await;
    let again = lease.emit(&file, &[account("account-2")], NOW + 2000).await;
    assert!(matches!(again, Err(RegistryError::Sync(_))), "{again:?}");
    assert_eq!(sync_log(&db, "group-file-1").await.unwrap().len(), 3);
    drop(lease);
    assert_eq!(registry.open_count(), 0);
}

fn logged_account(stamp: &str, row: &str) -> (Message, LogEntry) {
    let message = Message {
        timestamp: stamp.parse().unwrap(),
        dataset: "accounts".to_owned(),
        row: row.to_owned(),
        column: "name".to_owned(),
        value: Value::String(row.to_owned()),
    };
    let envelope = message.to_envelope().unwrap();
    let entry = LogEntry {
        timestamp: envelope.timestamp,
        content: envelope.content,
    };
    (message, entry)
}

#[tokio::test]
async fn a_push_after_one_that_died_brings_the_copy_up_to_both_batches() {
    let (_data, db, registry, owner) = home().await;
    let file = uploaded(&registry, &db, &owner, "file-1").await;
    let id = FileId::parse("file-1").unwrap();
    let (_, died) = logged_account("2026-03-05T14:22:07.623Z-0000-b1b2c3d4e5f60718", "first");
    {
        let mut lease = registry.lock(&id).await;
        lease.budget(&file, NOW).await.unwrap();
        lease.log_will_change().await;
        append_sync_messages(&db, "group-file-1", &[died])
            .await
            .unwrap();
    }

    // The next writer is another push: it appends and applies only its own batch.
    let (message, entry) =
        logged_account("2026-03-05T14:23:07.623Z-0000-c1c2c3d4e5f60718", "second");
    let mut lease = registry.lock(&id).await;
    lease.log_will_change().await;
    append_sync_messages(&db, "group-file-1", &[entry])
        .await
        .unwrap();
    lease.apply(&file, &[message], NOW + 1000).await.unwrap();
    let budget = lease.budget(&file, NOW + 2000).await.unwrap();
    let rows = Accounts::find().all(budget.db()).await.unwrap();
    let mut names: Vec<_> = rows.into_iter().map(|row| row.id).collect();
    names.sort();
    assert_eq!(names, ["first", "second"]);
}

#[tokio::test]
async fn a_lease_is_queued_for_with_its_holder_and_handed_to_the_first_waiter() {
    let (_data, _db, registry, _) = home().await;
    let id = FileId::parse("file-1").unwrap();
    assert_eq!(registry.queued(&id), 0);
    let held = registry.lock(&id).await;
    let (first, second) = (registry.lock(&id), registry.lock(&id));
    tokio::pin!(first, second);
    // A zero timeout polls each once, which puts it in line.
    for waiter in [first.as_mut(), second.as_mut()] {
        assert!(tokio::time::timeout(Duration::ZERO, waiter).await.is_err());
    }
    assert_eq!(registry.queued(&id), 3);
    drop(held);
    let lease = first.await;
    assert!(
        tokio::time::timeout(Duration::ZERO, second.as_mut())
            .await
            .is_err()
    );
    assert_eq!(registry.queued(&id), 2);
    drop(lease);
    drop(second.await);
    assert_eq!(registry.queued(&id), 0);
}
