//! Names in a message are data from an untrusted client: one that is not a writable table and
//! column of this budget is deferred or refused, and never reaches a statement.

use crate::support::{BASE, cell, message, messages_pending, new_budget, scalar, schema};
use fgbudget_sync_core::{Change, SyncError};
use fgbudget_sync_values::Value;

const ROW: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e01";

fn timestamp(counter: usize) -> String {
    format!("2026-03-05T14:22:07.123Z-{counter:04X}-1111aaaa2222bbbb")
}

#[tokio::test]
async fn a_peer_cannot_name_its_way_into_a_statement() {
    let dir = tempfile::tempdir().unwrap();
    let (budget, _) = new_budget(dir.path()).await;
    let db = budget.db();
    let before = schema(db).await;
    let migrations: i64 = scalar(db, "SELECT count(*) FROM __migrations__").await;

    // Injection attempts, sync's own tables, the client's bookkeeping, SQLite's catalog, a
    // view, the row address and SQLite's hidden row id.
    let hostile = [
        (r#"accounts"; DROP TABLE accounts; --"#, "name"),
        ("accounts", r#"name" = 'x', "tombstone"#),
        ("accounts'; DELETE FROM accounts; --", "name"),
        ("accounts", "name = name; --"),
        ("messages_clock", "clock"),
        ("messages_crdt", "value"),
        ("messages_pending", "value"),
        ("__migrations__", "id"),
        ("__meta__", "value"),
        ("kvcache", "value"),
        ("sqlite_master", "sql"),
        ("sqlite_sequence", "seq"),
        ("v_transactions", "amount"),
        ("main.accounts", "name"),
        ("accounts", "id"),
        ("accounts", "rowid"),
        ("accounts", "_rowid_"),
        ("accounts", ""),
        ("", "name"),
        ("accounts\0", "name"),
    ];
    let batch: Vec<_> = hostile
        .iter()
        .enumerate()
        .map(|(index, (dataset, column))| {
            message(&timestamp(index), dataset, ROW, column, "S:hostile")
        })
        .collect();
    let applied = budget.apply(&batch, BASE + 5000).await.unwrap();

    // Logged and counted like any message, kept for a release that knows the name, not run.
    assert_eq!(applied.recorded, hostile.len());
    assert_eq!(applied.deferred, hostile.len());
    let pending = messages_pending(db).await;
    assert_eq!(pending.as_array().unwrap().len(), hostile.len());
    assert_eq!(schema(db).await, before);
    assert_eq!(cell(db, "accounts", "id", ROW).await, None);
    assert_eq!(scalar::<i64>(db, "SELECT count(*) FROM accounts").await, 0);
    assert_eq!(
        scalar::<i64>(db, "SELECT count(*) FROM __migrations__").await,
        migrations
    );
    assert_eq!(
        scalar::<i64>(db, "SELECT count(*) FROM messages_clock").await,
        1
    );

    // SQLite matches names without regard to ASCII case, and so does the schema.
    let cased = [message(
        &timestamp(100),
        "ACCOUNTS",
        ROW,
        "NAME",
        "S:Everyday",
    )];
    let applied = budget.apply(&cased, BASE + 5000).await.unwrap();
    assert_eq!(applied.deferred, 0);
    let name = cell(db, "accounts", "name", ROW).await.unwrap();
    assert_eq!(name[1], "Everyday");
}

#[tokio::test]
async fn the_server_cannot_emit_outside_the_schema() {
    let dir = tempfile::tempdir().unwrap();
    let (budget, _) = new_budget(dir.path()).await;
    let name = || vec![("name".to_owned(), Value::String("Everyday".to_owned()))];
    let insert = |table: &str, columns| Change::Insert {
        table: table.to_owned(),
        id: ROW.to_owned(),
        columns,
    };
    let update = |columns| Change::Update {
        table: "accounts".to_owned(),
        id: ROW.to_owned(),
        columns,
    };
    let hostile = vec![(r#"name" = 'x', "tombstone"#.to_owned(), Value::Number(1.0))];
    let address = vec![("id".to_owned(), Value::String("other".to_owned()))];
    let not_finite = vec![("sort_order".to_owned(), Value::Number(f64::NAN))];
    let unknown = vec![("name".to_owned(), Value::Unknown("Z:1".to_owned()))];

    let refused = [
        (
            insert(r#"accounts"; DROP TABLE accounts; --"#, name()),
            "table",
        ),
        (insert("messages_crdt", name()), "table"),
        (insert("v_transactions", name()), "table"),
        (insert("accounts", hostile), "column"),
        (insert("accounts", address), "column"),
        (insert("accounts", Vec::new()), "empty"),
        (insert("accounts", not_finite), "value"),
        (insert("accounts", unknown), "value"),
        (update(name()), "missing"),
    ];
    for (change, why) in refused {
        let error = budget.emit(&[change], BASE).await.unwrap_err();
        let is_expected = match why {
            "table" => matches!(error, SyncError::UnknownTable(_)),
            "column" => matches!(error, SyncError::UnknownColumn { .. }),
            "empty" => matches!(error, SyncError::EmptyChange),
            "value" => matches!(error, SyncError::Value(_)),
            _ => matches!(error, SyncError::RowMissing(_)),
        };
        assert!(is_expected, "{why}: {error}");
    }
    assert!(matches!(
        budget.emit(&[], BASE).await.unwrap_err(),
        SyncError::EmptyChange
    ));

    // A refused batch leaves nothing: no row, no message, and the clock where it was.
    let both = [insert("accounts", name()), insert("accounts", name())];
    let error = budget.emit(&both, BASE).await.unwrap_err();
    assert!(matches!(error, SyncError::RowExists(_)));
    let db = budget.db();
    assert_eq!(scalar::<i64>(db, "SELECT count(*) FROM accounts").await, 0);
    assert_eq!(
        scalar::<i64>(db, "SELECT count(*) FROM messages_crdt").await,
        0
    );
    assert_eq!(budget.clock().await.unwrap().timestamp.millis(), 0);
}
