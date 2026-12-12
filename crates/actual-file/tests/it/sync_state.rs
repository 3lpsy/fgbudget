//! The sync state a server-packed file carries.

use crate::support::{scalar, table};
use fgbudget_actual_file::{
    BudgetFileError, Clock, LogMessage, Metadata, SyncState, create, read_clock, write_sync_state,
};
use fgbudget_hlc::Timestamp;
use fgbudget_merkle::Trie;
use serde_json::json;

fn message(timestamp: &str, column: &str, value: &str) -> LogMessage {
    LogMessage {
        timestamp: timestamp.parse().unwrap(),
        dataset: "accounts".to_owned(),
        row: "8f6f0e9c-0f0e-4b53-9f2c-6f1f2c7a9d10".to_owned(),
        column: column.to_owned(),
        value: value.to_owned(),
    }
}

fn clock(timestamp: &str, messages: &[LogMessage]) -> Clock {
    let mut merkle = Trie::default();
    for message in messages {
        merkle.insert(&message.timestamp);
    }
    merkle.prune();
    Clock {
        timestamp: timestamp.parse().unwrap(),
        merkle,
    }
}

#[tokio::test]
async fn the_log_and_clock_replace_what_the_file_held() {
    let dir = tempfile::tempdir().unwrap();
    let mut metadata = Metadata::new("b-1", "B");
    let db = create(dir.path(), &metadata).await.unwrap();
    assert_eq!(read_clock(&db).await.unwrap(), None);
    let old = [message(
        "2026-01-01T00:00:00.000Z-0000-aaaaaaaaaaaaaaaa",
        "name",
        "S:Old",
    )];
    let state = clock("2026-01-01T00:00:00.000Z-0000-aaaaaaaaaaaaaaaa", &old);
    let state = SyncState {
        messages: &old,
        clock: &state,
    };
    write_sync_state(&db, &mut metadata, &state).await.unwrap();

    // More rows than one insert statement takes.
    let mut log: Vec<LogMessage> = (0..2500)
        .map(|n| {
            message(
                &format!("2026-02-03T04:05:06.007Z-{n:04X}-bbbbbbbbbbbbbbbb"),
                "name",
                "S:Checking",
            )
        })
        .collect();
    log.push(message(
        "2026-02-03T04:05:07.000Z-0000-bbbbbbbbbbbbbbbb",
        "offbudget",
        "N:0",
    ));
    let now = "2026-02-03T04:05:08.000Z-0000-cccccccccccccccc";
    let server = clock(now, &log);
    let state = SyncState {
        messages: &log,
        clock: &server,
    };
    write_sync_state(&db, &mut metadata, &state).await.unwrap();

    assert_eq!(
        scalar::<i64>(&db, "SELECT count(*) FROM messages_crdt").await,
        2501
    );
    let last = "SELECT json_array(timestamp, dataset, row, column, value, typeof(value)) \
                FROM messages_crdt ORDER BY id DESC LIMIT 1";
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&scalar::<String>(&db, last).await).unwrap(),
        json!([
            log[2500].timestamp.to_string(),
            "accounts",
            log[2500].row,
            "offbudget",
            "N:0",
            "text"
        ])
    );
    let in_order: i64 = scalar(
        &db,
        "SELECT count(*) FROM messages_crdt a JOIN messages_crdt b ON b.id = a.id + 1 \
         WHERE b.timestamp <= a.timestamp",
    )
    .await;
    assert_eq!(in_order, 0);
    assert_eq!(
        table(&db, "messages_clock").await,
        json!([{
            "id": 1,
            "clock": format!(r#"{{"timestamp":"{now}","merkle":{}}}"#, server.merkle.to_json().unwrap()),
        }])
    );
    assert_eq!(read_clock(&db).await.unwrap(), Some(server));
    assert_eq!(metadata.last_synced_timestamp.as_deref(), Some(now));
    assert_eq!(metadata.reset_clock, Some(true));
}

#[test]
fn a_clock_is_the_text_a_client_stores() {
    let text = r#"{"timestamp":"2026-02-03T04:05:08.000Z-0000-cccccccccccccccc","merkle":{"1":{"hash":-1695118413},"hash":-1695118413}}"#;
    let clock = Clock::from_json(text).unwrap();
    assert_eq!(
        clock.timestamp,
        "2026-02-03T04:05:08.000Z-0000-cccccccccccccccc"
            .parse::<Timestamp>()
            .unwrap()
    );
    assert_eq!(clock.to_json().unwrap(), text);
    // A client's first clock: an empty trie, which is not `{"hash":0}`.
    let first = r#"{"timestamp":"1970-01-01T00:00:00.000Z-0000-cccccccccccccccc","merkle":{}}"#;
    assert_eq!(Clock::from_json(first).unwrap().to_json().unwrap(), first);

    for text in [
        "",
        "not json",
        "[]",
        r#"{"timestamp":"today","merkle":{}}"#,
        r#"{"timestamp":"2026-02-03T04:05:08.000Z-0000-cccccccccccccccc","merkle":[]}"#,
    ] {
        assert!(matches!(
            Clock::from_json(text),
            Err(BudgetFileError::InvalidClock)
        ));
    }
}
