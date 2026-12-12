//! Every scenario of `tests/vectors/sync_apply.json`: the same messages and local changes that
//! upstream's client code applied, and the database it was left with.

use crate::support;
use crate::support::{cell, loose, message, messages_crdt, messages_pending, new_budget, scalar};
use fgbudget_actual_file::read_clock;
use fgbudget_sync_core::{Applied, Budget, Change, Message};
use fgbudget_sync_values::{Value, deserialize};
use sea_orm::DatabaseConnection;
use serde_json::{Map, Value as Json, json};

const VECTORS: &str = include_str!("../../../../tests/vectors/sync_apply.json");
const TABLE_COUNT: &str = "SELECT count(*) FROM sqlite_master WHERE type = 'table'";

fn text<'a>(value: &'a Json, key: &str) -> &'a str {
    value[key].as_str().unwrap()
}

fn list<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value[key].as_array().unwrap()
}

fn pref_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Number(number) => json!(number),
        Value::String(text) | Value::Unknown(text) => json!(text),
    }
}

/// What the step handed back for `metadata.json`, as the vector's `prefs` object.
fn prefs(applied: &Applied) -> Json {
    let prefs = applied.prefs.iter();
    Json::Object(
        prefs
            .map(|pref| (pref.key.clone(), pref_json(&pref.value)))
            .collect(),
    )
}

fn messages(step: &Json) -> Vec<Message> {
    let read = |m: &Json| {
        message(
            text(m, "timestamp"),
            text(m, "dataset"),
            text(m, "row"),
            text(m, "column"),
            text(m, "value"),
        )
    };
    list(step, "messages").iter().map(read).collect()
}

fn change(change: &Json) -> Change {
    let name = |key: &str| text(change, key).to_owned();
    let columns = || -> Vec<(String, Value)> {
        let column = |column: &Json| {
            let value = deserialize(column[1].as_str().unwrap()).unwrap();
            (column[0].as_str().unwrap().to_owned(), value)
        };
        list(change, "columns").iter().map(column).collect()
    };
    match text(change, "op") {
        "insert" => Change::Insert {
            table: name("table"),
            id: name("id"),
            columns: columns(),
        },
        "update" => Change::Update {
            table: name("table"),
            id: name("id"),
            columns: columns(),
        },
        "delete" => Change::Tombstone {
            table: name("table"),
            id: name("id"),
        },
        "pref" => Change::SetPref {
            key: name("key"),
            value: deserialize(text(change, "value")).unwrap(),
        },
        other => panic!("unknown op {other}"),
    }
}

async fn receive(budget: &Budget, step: &Json, at: &str) -> Applied {
    let now = step["now"].as_u64().unwrap();
    let applied = budget.apply(&messages(step), now).await.unwrap();
    if step["without_recv"].as_bool() == Some(true) {
        // Upstream refuses the batch; the live copy takes the data and keeps its clock.
        assert_eq!(
            text(&step["after"], "upstream_receive_error"),
            "clock-drift"
        );
        assert!(applied.clock_refused.is_some_and(|e| e.is_drift()), "{at}");
    } else {
        assert_eq!(applied.clock_refused, None, "{at}");
        let returned = applied.recorded - applied.deferred;
        assert_eq!(json!(returned), step["after"]["returned"], "{at}");
    }
    assert_eq!(
        applied.recorded + applied.duplicates,
        list(step, "messages").len(),
        "{at}"
    );
    applied
}

async fn emit(budget: &Budget, step: &Json, at: &str) -> Applied {
    let now = step["now"].as_u64().unwrap();
    let changes: Vec<Change> = list(step, "changes").iter().map(change).collect();
    let emission = budget.emit(&changes, now).await.unwrap();
    let applied = emission.applied().clone();
    let sent = emission.commit().await.unwrap();
    let sent: Vec<Json> = sent
        .iter()
        .map(|message| {
            json!({
                "timestamp": message.timestamp.to_string(),
                "dataset": message.dataset,
                "row": message.row,
                "column": message.column,
                "value": message.encoded_value().unwrap(),
            })
        })
        .collect();
    assert_eq!(Json::Array(sent), step["after"]["messages"], "{at}");
    applied
}

async fn assert_rows(db: &DatabaseConnection, rows: &Map<String, Json>, name: &str) {
    for (table, rows) in rows {
        for (id, row) in rows.as_object().unwrap() {
            let Some(columns) = row.as_object() else {
                assert_eq!(cell(db, table, "id", id).await, None, "{name} {table} {id}");
                continue;
            };
            for (column, want) in columns {
                let got = cell(db, table, column, id).await;
                let got = got.unwrap_or_else(|| panic!("{name}: no row {id} in {table}"));
                assert_eq!(loose(&got), loose(want), "{name} {table} {id} {column}");
            }
        }
    }
}

async fn run(scenario: &Json) {
    let name = text(scenario, "name");
    let dir = tempfile::tempdir().unwrap();
    let (budget, _) = new_budget(dir.path()).await;
    let tables: i64 = scalar(budget.db(), TABLE_COUNT).await;

    for (index, step) in list(scenario, "steps").iter().enumerate() {
        let at = format!("{name} step {index}");
        let applied = match text(step, "kind") {
            "receive" => receive(&budget, step, &at).await,
            "emit" => emit(&budget, step, &at).await,
            other => panic!("unknown step {other}"),
        };
        assert_eq!(
            loose(&prefs(&applied)),
            loose(&step["after"]["prefs"]),
            "{at}"
        );
        let clock = budget.clock().await.unwrap();
        assert_eq!(
            clock.timestamp.to_string(),
            text(&step["after"], "clock_timestamp"),
            "{at}"
        );
    }

    let expect = &scenario["expect"];
    let db = budget.db();
    assert_rows(db, expect["rows"].as_object().unwrap(), name).await;
    assert_eq!(messages_crdt(db).await, expect["messages_crdt"], "{name}");
    assert_eq!(
        messages_pending(db).await,
        expect["messages_pending"],
        "{name}"
    );
    let clock = read_clock(db).await.unwrap().unwrap();
    assert_eq!(clock.to_json().unwrap(), text(expect, "clock"), "{name}");
    // No message made or dropped a table.
    assert_eq!(scalar::<i64>(db, TABLE_COUNT).await, tables, "{name}");
}

#[tokio::test]
async fn every_scenario_matches_upstream() {
    let vectors: Json = serde_json::from_str(VECTORS).unwrap();
    assert_eq!(text(&vectors, "node"), support::NODE);
    let scenarios = list(&vectors, "scenarios");
    assert_eq!(scenarios.len(), 20);
    for scenario in scenarios {
        run(scenario).await;
    }
}
