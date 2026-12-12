//! The server as a peer: what it emits rebuilds the same budget from a blob and the log, and
//! what it packs is a file a client agrees with at once.

use std::path::Path;

use crate::support::{BASE, cell, dump, message, messages_crdt, new_budget, node, scalar};
use fgbudget_actual_file::{DB_FILE, Limits, Metadata, OpenMode, open, read_clock, unpack};
use fgbudget_merkle::Trie;
use fgbudget_sync_core::{Budget, Change, Message, SyncError, generate_node_id, pack, rebuild};
use fgbudget_sync_values::Value;
use sea_orm::ConnectionTrait;

const ACCOUNT: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e01";
const PAYEE: &str = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c01";
const CLIENT: &str = "2026-03-05T14:22:07.123Z-0000-1111aaaa2222bbbb";

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn columns(columns: &[(&str, Value)]) -> Vec<(String, Value)> {
    let owned = |(name, value): &(&str, Value)| ((*name).to_owned(), value.clone());
    columns.iter().map(owned).collect()
}

async fn emit(budget: &Budget, changes: &[Change], now: u64) -> Vec<Message> {
    let emission = budget.emit(changes, now).await.unwrap();
    emission.commit().await.unwrap()
}

/// Unpacks a packed budget into `dir`, as an upload or a download would arrive.
async fn unpacked(zip: &[u8], dir: &Path) -> Metadata {
    unpack(zip, &Limits::default(), dir).await.unwrap().metadata
}

/// A budget with one client message and a spread of the server's own changes, and its log.
async fn lived_in(budget: &Budget) -> Vec<Message> {
    let mut log = vec![message(CLIENT, "payees", PAYEE, "name", "S:Corner Shop")];
    budget.apply(&log, BASE + 10).await.unwrap();
    let account = Change::Insert {
        table: "accounts".to_owned(),
        id: ACCOUNT.to_owned(),
        columns: columns(&[
            ("name", text("Savings")),
            ("offbudget", Value::Number(0.0)),
            ("sort_order", Value::Number(8192.25)),
            ("account_group_id", Value::Null),
        ]),
    };
    let mapping = Change::Insert {
        table: "payee_mapping".to_owned(),
        id: PAYEE.to_owned(),
        columns: columns(&[("targetId", text(PAYEE))]),
    };
    log.extend(emit(budget, &[account, mapping], BASE + 1000).await);
    let rename = Change::Update {
        table: "accounts".to_owned(),
        id: ACCOUNT.to_owned(),
        columns: columns(&[("name", text("Rainy day"))]),
    };
    let delete = Change::Tombstone {
        table: "payees".to_owned(),
        id: PAYEE.to_owned(),
    };
    let title = Change::SetPref {
        key: "budgetName".to_owned(),
        value: text("Renamed by the server"),
    };
    log.extend(emit(budget, &[rename, delete, title], BASE + 2000).await);
    log
}

#[tokio::test]
async fn a_rebuild_from_the_blob_and_the_log_is_the_live_copy() {
    let live_dir = tempfile::tempdir().unwrap();
    let (live, metadata) = new_budget(live_dir.path()).await;
    let scratch = tempfile::tempdir().unwrap();
    let blob = pack(&live, &metadata, Vec::new(), scratch.path())
        .await
        .unwrap();
    let log = lived_in(&live).await;
    assert_eq!(log.len(), 9);
    assert!(
        log.windows(2)
            .all(|pair| pair[0].timestamp < pair[1].timestamp)
    );
    assert_eq!(
        cell(live.db(), "payees", "tombstone", PAYEE).await.unwrap()[1],
        1
    );

    let fresh_dir = tempfile::tempdir().unwrap();
    unpacked(&blob, fresh_dir.path()).await;
    let (fresh, rebuilt) = rebuild(fresh_dir.path(), &log, node(), BASE + 9000)
        .await
        .unwrap();
    assert!(rebuilt.is_consistent());
    assert_eq!(rebuilt.applied.recorded, log.len());
    assert_eq!(rebuilt.applied.duplicates, 0);
    assert_eq!(rebuilt.applied.budget_name(), Some("Renamed by the server"));
    let renamed = Metadata::read(fresh_dir.path()).await.unwrap();
    assert_eq!(
        renamed.budget_name.as_deref(),
        Some("Renamed by the server")
    );

    assert_eq!(dump(fresh.db()).await, dump(live.db()).await);
    assert_eq!(
        messages_crdt(fresh.db()).await,
        messages_crdt(live.db()).await
    );
    let (ours, theirs) = (fresh.clock().await.unwrap(), live.clock().await.unwrap());
    assert_eq!(ours.merkle.root_hash(), theirs.merkle.root_hash());
    assert_eq!(ours.timestamp.node(), node());

    // Rebuilding again changes nothing: every logged message is already there.
    fresh.close().await.unwrap();
    let (fresh, again) = rebuild(fresh_dir.path(), &log, node(), BASE + 9000)
        .await
        .unwrap();
    assert_eq!(again.applied.recorded, 0);
    assert_eq!(again.applied.duplicates, log.len());
    assert!(again.is_consistent());
    assert_eq!(dump(fresh.db()).await, dump(live.db()).await);
}

#[tokio::test]
async fn a_pack_counts_in_its_trie_exactly_the_messages_it_carries() {
    let live_dir = tempfile::tempdir().unwrap();
    let (live, metadata) = new_budget(live_dir.path()).await;
    let log = lived_in(&live).await;
    // A message the group log never got stays out of the download's log and trie.
    let local = [message(
        "2026-03-05T14:22:08.000Z-0000-9999cccc8888dddd",
        "accounts",
        ACCOUNT,
        "mask",
        "S:0042",
    )];
    live.apply(&local, BASE + 3000).await.unwrap();

    let scratch = tempfile::tempdir().unwrap();
    let zip = pack(&live, &metadata, log.clone(), scratch.path())
        .await
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let packed = unpacked(&zip, dir.path()).await;
    let db = open(&dir.path().join(DB_FILE), OpenMode::ReadOnly)
        .await
        .unwrap();

    let carried = messages_crdt(&db).await;
    let carried = carried.as_array().unwrap();
    assert_eq!(carried.len(), log.len());
    let mut counted = Trie::default();
    for (row, logged) in carried.iter().zip(&log) {
        assert_eq!(row["timestamp"], logged.timestamp.to_string());
        assert_eq!(row["value"], logged.encoded_value().unwrap());
        counted.insert(&logged.timestamp);
    }
    counted.prune();
    let clock = read_clock(&db).await.unwrap().unwrap();
    assert_eq!(clock.merkle, counted);
    assert_eq!(clock.timestamp, live.clock().await.unwrap().timestamp);
    assert_eq!(
        packed.last_synced_timestamp,
        Some(clock.timestamp.to_string())
    );
    assert_eq!(packed.reset_clock, Some(true));
    assert_eq!(scalar::<i64>(&db, "SELECT count(*) FROM kvcache").await, 0);
    // The server's own indexes stay with its copy: a client gets the schema it knows.
    let own = "SELECT count(*) FROM sqlite_master WHERE name LIKE 'fgbudget%'";
    assert_eq!(scalar::<i64>(&db, own).await, 0);
    assert_eq!(scalar::<i64>(live.db(), own).await, 5);
    // The tables are the live copy's, and the live copy kept its own log.
    assert_eq!(dump(&db).await, dump(live.db()).await);
    let kept = messages_crdt(live.db()).await;
    assert_eq!(kept.as_array().unwrap().len(), log.len() + 1);

    // A log the live copy has not applied cannot be packed: the trie would count a message
    // whose effect the tables lack.
    let mut ahead = log.clone();
    ahead.push(message(
        "2026-03-05T14:22:30.000Z-0000-1111aaaa2222bbbb",
        "accounts",
        ACCOUNT,
        "name",
        "S:Never applied",
    ));
    let scratch = tempfile::tempdir().unwrap();
    let error = pack(&live, &metadata, ahead, scratch.path())
        .await
        .unwrap_err();
    assert!(matches!(error, SyncError::LogNotApplied(1)));
}

#[tokio::test]
async fn a_rebuild_reports_a_blob_that_disagrees_with_the_log() {
    let live_dir = tempfile::tempdir().unwrap();
    let (live, metadata) = new_budget(live_dir.path()).await;
    let log = lived_in(&live).await;
    let scratch = tempfile::tempdir().unwrap();
    let blob = pack(&live, &metadata, log.clone(), scratch.path())
        .await
        .unwrap();
    let server = generate_node_id();

    // The uploader held messages the group log lacks: nothing is lost, and it is reported.
    let dir = tempfile::tempdir().unwrap();
    unpacked(&blob, dir.path()).await;
    let (budget, rebuilt) = rebuild(dir.path(), &log[..4], server, BASE + 9000)
        .await
        .unwrap();
    assert_eq!(rebuilt.blob_only, log.len() - 4);
    assert_eq!(rebuilt.applied.duplicates, 4);
    assert!(rebuilt.is_blob_trie_sound);
    assert!(!rebuilt.is_consistent());
    assert_eq!(dump(budget.db()).await, dump(live.db()).await);
    assert_eq!(budget.clock().await.unwrap().timestamp.node(), server);

    // A stored trie that does not count the blob's own log, then a clock that is not JSON:
    // both are reported, and the live copy's trie is computed from the log it holds.
    for clock in [
        r#"{"timestamp":"2026-03-05T14:22:09.123Z-0000-1111aaaa2222bbbb","merkle":{"hash":5}}"#,
        "not a clock",
    ] {
        let dir = tempfile::tempdir().unwrap();
        unpacked(&blob, dir.path()).await;
        let db = open(&dir.path().join(DB_FILE), OpenMode::ReadWrite)
            .await
            .unwrap();
        db.execute_unprepared(&format!("UPDATE messages_clock SET clock = '{clock}'"))
            .await
            .unwrap();
        db.close().await.unwrap();
        let (budget, rebuilt) = rebuild(dir.path(), &log, server, BASE + 9000)
            .await
            .unwrap();
        assert!(!rebuilt.is_blob_trie_sound);
        assert_eq!(rebuilt.blob_only, 0);
        let ours = budget.clock().await.unwrap().merkle.root_hash();
        assert_eq!(ours, live.clock().await.unwrap().merkle.root_hash());
    }
}

#[tokio::test]
async fn a_rebuild_replays_what_the_blob_had_deferred() {
    let live_dir = tempfile::tempdir().unwrap();
    let (live, metadata) = new_budget(live_dir.path()).await;
    let scratch = tempfile::tempdir().unwrap();
    let blob = pack(&live, &metadata, Vec::new(), scratch.path())
        .await
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    unpacked(&blob, dir.path()).await;
    // As an older client left it: a message for a column it lacked and this release has.
    let db = open(&dir.path().join(DB_FILE), OpenMode::ReadWrite)
        .await
        .unwrap();
    let pending = format!(
        "INSERT INTO messages_pending (timestamp, dataset, row, column, value) \
         VALUES ('{CLIENT}', 'accounts', '{ACCOUNT}', 'name', 'S:Deferred'), \
                ('{CLIENT}', 'future_things', 'f-1', 'label', 'S:Still unknown')"
    );
    db.execute_unprepared(&pending).await.unwrap();
    db.close().await.unwrap();

    let (budget, rebuilt) = rebuild(dir.path(), &[], node(), BASE).await.unwrap();
    assert_eq!(rebuilt.replayed, 1);
    let name = cell(budget.db(), "accounts", "name", ACCOUNT)
        .await
        .unwrap();
    assert_eq!(name[1], "Deferred");
    let waiting = "SELECT count(*) FROM messages_pending";
    assert_eq!(scalar::<i64>(budget.db(), waiting).await, 1);
}
