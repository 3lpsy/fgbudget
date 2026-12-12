use std::sync::Arc;
use std::time::Duration;

use fgbudget_logging::{Level, LogEntry, LogOrder, LogQuery};
use sea_orm::sqlx::sqlite::SqliteConnectOptions;
use sea_orm::sqlx::{self, ConnectOptions};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use crate::{LogStore, Retention, run};

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// An invented now: every record's time is counted back from it.
const NOW_MS: i64 = 1_800_000_000_000;

fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

fn entry(at_ms: i64, level: Level, message: &str, with: Value) -> LogEntry {
    LogEntry {
        seq: 0,
        at_ms,
        level,
        target: "fgbudget_invented::unit".to_owned(),
        message: message.to_owned(),
        fields: fields(with),
    }
}

async fn opened() -> (TempDir, LogStore) {
    let dir = tempfile::tempdir().unwrap();
    let store = LogStore::open(&dir.path().join("logs.db")).await.unwrap();
    (dir, store)
}

/// Five records an hour apart, oldest first, the last one now.
fn five() -> Vec<LogEntry> {
    vec![
        entry(
            NOW_MS - 4 * HOUR_MS,
            Level::Info,
            "server started",
            json!({}),
        ),
        entry(
            NOW_MS - 3 * HOUR_MS,
            Level::Debug,
            "request",
            json!({"request_id": "aa11", "route": "/api/v1/months"}),
        ),
        entry(
            NOW_MS - 2 * HOUR_MS,
            Level::Warn,
            "slow request",
            json!({"request_id": "bb22", "elapsed_ms": 1420}),
        ),
        entry(
            NOW_MS - HOUR_MS,
            Level::Error,
            "worker job failed",
            json!({"job": "bank_sync", "request_id": "bb22"}),
        ),
        entry(NOW_MS, Level::Info, "50% of a_b done", json!({})),
    ]
}

/// The `n`th of a run of request lines, each with a request id of its own.
fn request_line(at_ms: i64, n: i64) -> LogEntry {
    let id = format!("{:016x}", n * 2_654_435_761);
    let message = format!("request {n} finished");
    entry(at_ms, Level::Info, &message, json!({"request_id": id}))
}

async fn messages(store: &LogStore, query: &LogQuery, order: LogOrder) -> Vec<String> {
    let found = store.page(query, order, None, 50).await.unwrap();
    found.into_iter().map(|entry| entry.message).collect()
}

fn text(text: &str) -> LogQuery {
    LogQuery {
        text: Some(text.to_owned()),
        ..LogQuery::default()
    }
}

#[tokio::test]
async fn store_pages_in_both_orders_by_cursor_and_by_number() {
    let (_dir, store) = opened().await;
    store.write(&five()).await.unwrap();
    let all = LogQuery::default();
    let newest = store
        .page(&all, LogOrder::NewestFirst, None, 2)
        .await
        .unwrap();
    let seqs: Vec<u64> = newest.iter().map(|entry| entry.seq).collect();
    assert_eq!(seqs, [5, 4, 3], "one past the limit");
    assert_eq!(
        newest[1].fields["job"], "bank_sync",
        "fields come back whole"
    );
    let older = store
        .page(&all, LogOrder::NewestFirst, Some(4), 5)
        .await
        .unwrap();
    assert_eq!(
        older.iter().map(|entry| entry.seq).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    let oldest = store
        .page(&all, LogOrder::OldestFirst, Some(2), 2)
        .await
        .unwrap();
    assert_eq!(
        oldest.iter().map(|entry| entry.seq).collect::<Vec<_>>(),
        [3, 4, 5]
    );
    let (second, total) = store
        .search(&all, LogOrder::OldestFirst, 1, 2)
        .await
        .unwrap();
    assert_eq!((second[0].seq, second[1].seq, total), (3, 4, 5));
}

#[tokio::test]
async fn store_narrows_by_level_target_request_and_time_range() {
    let (_dir, store) = opened().await;
    store.write(&five()).await.unwrap();
    let loud = LogQuery {
        level: Some(Level::Warn),
        ..LogQuery::default()
    };
    let found = messages(&store, &loud, LogOrder::OldestFirst).await;
    assert_eq!(found, ["slow request", "worker job failed"]);
    let one_request = LogQuery {
        request_id: Some("bb22".to_owned()),
        target_prefix: Some("fgbudget_invented".to_owned()),
        ..LogQuery::default()
    };
    assert_eq!(
        messages(&store, &one_request, LogOrder::NewestFirst)
            .await
            .len(),
        2
    );
    let elsewhere = LogQuery {
        target_prefix: Some("fgbudget_other".to_owned()),
        ..LogQuery::default()
    };
    assert!(
        messages(&store, &elsewhere, LogOrder::NewestFirst)
            .await
            .is_empty()
    );
    // Both ends are inclusive.
    let middle = LogQuery {
        since_ms: Some(NOW_MS - 3 * HOUR_MS),
        until_ms: Some(NOW_MS - HOUR_MS),
        ..LogQuery::default()
    };
    let found = messages(&store, &middle, LogOrder::NewestFirst).await;
    assert_eq!(found, ["worker job failed", "slow request", "request"]);
    let (_, total) = store
        .search(&middle, LogOrder::NewestFirst, 0, 1)
        .await
        .unwrap();
    assert_eq!(total, 3);
    let later = LogQuery {
        since_ms: Some(NOW_MS + 1),
        ..LogQuery::default()
    };
    assert!(
        messages(&store, &later, LogOrder::NewestFirst)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn store_finds_text_in_messages_and_fields_whatever_the_case_or_length() {
    let (_dir, store) = opened().await;
    store.write(&five()).await.unwrap();
    let newest = LogOrder::NewestFirst;
    // Three characters or more are answered by the index, in the message and in the fields.
    assert_eq!(
        messages(&store, &text("SLOW req"), newest).await,
        ["slow request"]
    );
    assert_eq!(
        messages(&store, &text("bank_sync"), newest).await,
        ["worker job failed"]
    );
    assert_eq!(
        messages(&store, &text("/api/v1/mon"), newest).await,
        ["request"]
    );
    let found = store
        .page(&text("request"), newest, Some(3), 5)
        .await
        .unwrap();
    assert_eq!(found.len(), 1, "a cursor pages a search too");
    // Shorter text scans, and its own wildcards and quotes are plain text.
    assert_eq!(
        messages(&store, &text("0%"), newest).await,
        ["50% of a_b done"]
    );
    assert_eq!(
        messages(&store, &text("a_"), newest).await,
        ["50% of a_b done"]
    );
    assert!(messages(&store, &text("a\"b"), newest).await.is_empty());
    assert!(
        messages(&store, &text("\" OR message"), newest)
            .await
            .is_empty()
    );
    // A field's name is text too: three records carry a `request_id`.
    let (_, total) = store.search(&text("request"), newest, 0, 1).await.unwrap();
    assert_eq!(total, 3);
}

/// A record logged from the bridge's client, as the Logs page names its target.
fn bridge_read(at_ms: i64) -> LogEntry {
    LogEntry {
        target: "fgbudget_simplefin::client".to_owned(),
        ..entry(
            at_ms,
            Level::Info,
            "read of a date range",
            json!({"windows": 1}),
        )
    }
}

#[tokio::test]
async fn store_finds_a_record_by_where_it_was_logged() {
    let (_dir, store) = opened().await;
    let mut records = five();
    records.push(bridge_read(NOW_MS + 1));
    store.write(&records).await.unwrap();
    let newest = LogOrder::NewestFirst;
    for typed in ["fgbudget_simplefin::client", "SIMPLEFIN", "n::c"] {
        let found = messages(&store, &text(typed), newest).await;
        assert_eq!(found, ["read of a date range"], "{typed}");
    }
    // Shorter than the index answers: the scan reads the target too.
    let found = messages(&store, &text("n:"), newest).await;
    assert_eq!(found, ["read of a date range"]);
    let (_, total) = store
        .search(&text("invented::unit"), newest, 0, 1)
        .await
        .unwrap();
    assert_eq!(total, 5);
}

#[tokio::test]
async fn store_indexes_the_targets_of_a_file_kept_from_before_they_were_searched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logs.db");
    let first = LogStore::open(&path).await.unwrap();
    first.write(&[bridge_read(NOW_MS)]).await.unwrap();
    first.close().await;
    // The file as it was kept before: its index held the message and the fields alone.
    let options = SqliteConnectOptions::new().filename(&path);
    let mut old = options.connect().await.unwrap();
    for statement in [
        "DROP TRIGGER record_search_added",
        "DROP TRIGGER record_search_removed",
        "DROP TABLE record_search",
        "CREATE VIRTUAL TABLE record_text USING fts5(
            message, fields, content = 'record', content_rowid = 'id', tokenize = 'trigram'
        )",
        "INSERT INTO record_text (record_text) VALUES ('rebuild')",
    ] {
        sqlx::query(statement).execute(&mut old).await.unwrap();
    }
    drop(old);

    let again = LogStore::open(&path).await.unwrap();
    let found = messages(&again, &text("simplefin::client"), LogOrder::NewestFirst).await;
    assert_eq!(found, ["read of a date range"]);
    again.write(&[bridge_read(NOW_MS + 1)]).await.unwrap();
    let found = messages(&again, &text("simplefin::client"), LogOrder::NewestFirst).await;
    assert_eq!(found.len(), 2);
}

#[tokio::test]
async fn store_keeps_its_records_and_numbering_across_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logs.db");
    let first = LogStore::open(&path).await.unwrap();
    first.write(&five()).await.unwrap();
    first.close().await;
    let again = LogStore::open(&path).await.unwrap();
    again
        .write(&[entry(NOW_MS + 1, Level::Info, "server started", json!({}))])
        .await
        .unwrap();
    let all = again
        .page(&LogQuery::default(), LogOrder::NewestFirst, None, 50)
        .await;
    let all = all.unwrap();
    assert_eq!((all.len(), all[0].seq), (6, 6));
    let starts = messages(&again, &text("server started"), LogOrder::OldestFirst).await;
    assert_eq!(starts.len(), 2, "a search reaches back past the restart");
}

#[tokio::test]
async fn store_waits_for_another_writer_instead_of_losing_the_batch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logs.db");
    LogStore::open(&path).await.unwrap().close().await;
    // On a reopened file a connection's first insert reads before it writes.
    let store = LogStore::open(&path).await.unwrap();
    let options = SqliteConnectOptions::new().filename(&path);
    let mut other = options.connect().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut other)
        .await
        .unwrap();
    let writer = store.clone();
    let mut writing = tokio::spawn(async move { writer.write(&five()).await });
    let early = tokio::time::timeout(Duration::from_millis(100), &mut writing).await;
    assert!(
        early.is_err(),
        "the write ended while the file was held: {early:?}"
    );
    sqlx::query("COMMIT").execute(&mut other).await.unwrap();
    writing.await.unwrap().unwrap();
    let all = store
        .page(&LogQuery::default(), LogOrder::OldestFirst, None, 50)
        .await;
    assert_eq!(all.unwrap().len(), 5);
}

#[tokio::test]
async fn store_prunes_by_age_then_by_size_and_search_forgets_what_went() {
    let (_dir, store) = opened().await;
    let old = entry(NOW_MS - 15 * DAY_MS, Level::Info, "long ago", json!({}));
    store.write(&[old]).await.unwrap();
    store.write(&five()).await.unwrap();
    let roomy = Retention {
        days: 14,
        bytes: u64::MAX,
    };
    assert_eq!(store.prune(roomy, NOW_MS).await.unwrap(), 1);
    assert!(
        messages(&store, &text("long ago"), LogOrder::NewestFirst)
            .await
            .is_empty()
    );
    assert_eq!(store.prune(roomy, NOW_MS).await.unwrap(), 0);

    let filler = "an invented line of some length ".repeat(8);
    let many: Vec<LogEntry> = (0..2_000)
        .map(|n| {
            entry(
                NOW_MS + n,
                Level::Info,
                &format!("{filler}{n}"),
                json!({"n": n}),
            )
        })
        .collect();
    store.write(&many).await.unwrap();
    let (records, bytes) = store.usage().await.unwrap();
    assert_eq!(records, 2_005);
    let tight = Retention {
        days: 14,
        bytes: bytes / 2,
    };
    let removed = store.prune(tight, NOW_MS).await.unwrap();
    let (kept, after) = store.usage().await.unwrap();
    assert!(removed > 900 && kept > 500, "{removed} went, {kept} stayed");
    assert!(after <= bytes * 6 / 10, "{after} of {bytes} bytes are left");
    // The oldest went: the newest is still there and still found.
    let newest = store
        .page(&text("length 1999"), LogOrder::NewestFirst, None, 5)
        .await;
    assert_eq!(newest.unwrap().len(), 1);
    assert!(
        messages(&store, &text("server started"), LogOrder::NewestFirst)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn store_finds_short_text_whatever_the_case_of_letters_past_ascii() {
    let (_dir, store) = opened().await;
    let records = [
        entry(NOW_MS, Level::Warn, "Échec du travail", json!({})),
        entry(NOW_MS, Level::Warn, "plain", json!({"result": "échec"})),
        entry(NOW_MS, Level::Warn, "ecole, no accent", json!({})),
        entry(NOW_MS, Level::Info, "Échec at info", json!({})),
    ];
    store.write(&records).await.unwrap();
    // One and two letters scan, three use the index: each way, either case finds the other.
    for needle in ["é", "É", "éC", "ÉCH"] {
        let query = LogQuery {
            level: Some(Level::Warn),
            ..text(needle)
        };
        for order in [LogOrder::OldestFirst, LogOrder::NewestFirst] {
            let found = store.page(&query, order, None, 1).await.unwrap();
            assert_eq!(found.len(), 2, "{needle}");
            let next = store
                .page(&query, order, Some(found[0].seq), 1)
                .await
                .unwrap();
            assert_eq!(next, found[1..], "{needle}");
            let (second, total) = store.search(&query, order, 1, 1).await.unwrap();
            assert_eq!((second, total), (next, 2), "{needle}");
        }
    }
}

#[tokio::test]
async fn short_unicode_search_does_not_fold_dotless_i_into_ascii() {
    let (_dir, store) = opened().await;
    store
        .write(&[
            entry(NOW_MS, Level::Info, "ingest", json!({})),
            entry(NOW_MS, Level::Info, "INGEST", json!({})),
            entry(NOW_MS, Level::Info, "ıngest", json!({})),
            entry(NOW_MS, Level::Info, "other", json!({"value": "ıng"})),
        ])
        .await
        .unwrap();
    for needle in ["ı", "ın", "ıng"] {
        for order in [LogOrder::OldestFirst, LogOrder::NewestFirst] {
            let query = text(needle);
            let found = store.page(&query, order, None, 1).await.unwrap();
            assert_eq!(found.len(), 2, "{needle}");
            assert!(
                found
                    .iter()
                    .all(|entry| entry.message != "ingest" && entry.message != "INGEST")
            );
            let next = store
                .page(&query, order, Some(found[0].seq), 1)
                .await
                .unwrap();
            assert_eq!(next, found[1..], "{needle}");
            let (second, total) = store.search(&query, order, 1, 1).await.unwrap();
            assert_eq!((second, total), (next, 2), "{needle}");
        }
    }
}

#[tokio::test]
async fn store_prunes_by_size_until_the_file_fits_however_uneven_its_records() {
    let (_dir, store) = opened().await;
    let mut records = vec![entry(NOW_MS, Level::Info, "small", json!({})); 900];
    records.extend(vec![
        entry(
            NOW_MS,
            Level::Info,
            &"large ".repeat(2_000),
            json!({})
        );
        100
    ]);
    store.write(&records).await.unwrap();
    let retention = Retention {
        days: 14,
        bytes: 256 * 1_024,
    };
    let removed = store.prune(retention, NOW_MS).await.unwrap();
    let (kept, bytes) = store.usage().await.unwrap();
    assert_eq!(removed + kept, 1_000);
    assert!(kept > 0);
    assert!(bytes <= retention.bytes, "{bytes} bytes remain");

    // An impossible limit terminates after removing every record.
    store
        .prune(
            Retention {
                bytes: 0,
                ..retention
            },
            NOW_MS,
        )
        .await
        .unwrap();
    assert_eq!(store.usage().await.unwrap().0, 0);
}

#[tokio::test]
async fn store_prunes_by_size_reading_the_file_once_aged_text_leaves_the_index() {
    let (_dir, store) = opened().await;
    let aged: Vec<LogEntry> = (0..5_000)
        .map(|n| request_line(NOW_MS - 15 * DAY_MS, n))
        .collect();
    let fresh: Vec<LogEntry> = (5_000..10_000).map(|n| request_line(NOW_MS, n)).collect();
    store.write(&aged).await.unwrap();
    store.write(&fresh).await.unwrap();
    let (_, full) = store.usage().await.unwrap();
    // The fresh half fits once the aged half's text is merged out of the index.
    let retention = Retention {
        days: 14,
        bytes: full * 7 / 10,
    };
    assert_eq!(store.prune(retention, NOW_MS).await.unwrap(), 5_000);
    let (kept, bytes) = store.usage().await.unwrap();
    assert_eq!(kept, 5_000, "only the aged records went");
    assert!(bytes <= retention.bytes, "{bytes} bytes remain");
}

#[tokio::test]
async fn store_prunes_by_size_to_near_the_bound_when_the_oldest_records_are_large() {
    let (_dir, store) = opened().await;
    let large = entry(NOW_MS, Level::Info, &"large ".repeat(2_000), json!({}));
    let mut records = vec![large; 100];
    records.extend((0..900).map(|n| request_line(NOW_MS, n)));
    store.write(&records).await.unwrap();
    let (_, full) = store.usage().await.unwrap();
    let retention = Retention {
        days: 14,
        bytes: full * 85 / 100,
    };
    let removed = store.prune(retention, NOW_MS).await.unwrap();
    let (_, bytes) = store.usage().await.unwrap();
    assert!(
        removed < 100,
        "{removed} went where some large records were enough"
    );
    assert!(
        bytes <= retention.bytes && bytes > retention.bytes / 2,
        "{bytes} of {} bytes remain",
        retention.bytes
    );
}

#[tokio::test]
async fn store_cuts_its_write_ahead_log_back_after_a_large_write() {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let (dir, store) = opened().await;
    let wal = || {
        std::fs::metadata(dir.path().join("logs.db-wal"))
            .unwrap()
            .len()
    };
    let large = entry(NOW_MS, Level::Info, &"large ".repeat(2_000), json!({}));
    store.write(&vec![large; 1_000]).await.unwrap();
    assert!(
        wal() > LIMIT,
        "{} bytes: the write is not large enough",
        wal()
    );
    // The next write starts the log over once the large one is checkpointed.
    store.write(&five()).await.unwrap();
    assert!(wal() <= LIMIT, "{} bytes are left beside the file", wal());
}

#[tokio::test]
async fn writer_stores_what_is_logged_and_never_its_own_failures() {
    let (dir, store) = opened().await;
    let store = Arc::new(store);
    let (guard, feed) = fgbudget_logging::capture_feed(64);
    tracing::info!(request_id = "cc33", "a line before the writer ran");
    let retention = Retention {
        days: 14,
        bytes: u64::MAX,
    };
    let running = run(store.clone(), feed, retention);
    tracing::warn!(session_token = "s3cret", "a line while it runs");
    fgbudget_logging::unfed(|| tracing::error!("the store's own trouble"));
    // Lets the writer and pruner run while their own lines would still be captured.
    tokio::time::sleep(Duration::from_millis(50)).await;
    drop(guard);
    // The writer closes the file when it stops; the test reads it through a fresh pool.
    running.shutdown().await;
    let path = dir.path().join("logs.db");
    let reopened = LogStore::open(&path).await.unwrap();
    let all = reopened
        .page(&LogQuery::default(), LogOrder::OldestFirst, None, 50)
        .await;
    let all = all.unwrap();
    let said: Vec<&str> = all.iter().map(|entry| entry.message.as_str()).collect();
    assert_eq!(
        said,
        ["a line before the writer ran", "a line while it runs"]
    );
    assert!(
        !all[1].fields.contains_key("session_token"),
        "redacted before it is queued"
    );
    let one = LogQuery {
        request_id: Some("cc33".to_owned()),
        ..LogQuery::default()
    };
    assert_eq!(
        messages(&reopened, &one, LogOrder::NewestFirst).await.len(),
        1
    );
}
