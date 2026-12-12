//! Helpers the integration tests share.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;

use fgbudget_actual_file::{Metadata, create};
use fgbudget_hlc::NodeId;
use fgbudget_sync_core::{Budget, Message};
use fgbudget_sync_values::deserialize_safe;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, QueryResult, Statement};
use serde_json::{Value as Json, json};

pub const NODE: &str = "a1b2c3d4e5f60718";
/// 2026-03-05T14:22:07.123Z, the wall time the invented messages are near.
pub const BASE: u64 = 1_772_720_527_123;

pub fn node() -> NodeId {
    NODE.parse().unwrap()
}

/// A new, empty budget in `dir`, open as the server's peer.
pub async fn new_budget(dir: &Path) -> (Budget, Metadata) {
    let metadata = Metadata::new("invented-budget-1a2b3c4", "Invented");
    let db = create(dir, &metadata).await.unwrap();
    (Budget::open(db, node()).await.unwrap(), metadata)
}

pub fn message(timestamp: &str, dataset: &str, row: &str, column: &str, value: &str) -> Message {
    Message {
        timestamp: timestamp.parse().unwrap(),
        dataset: dataset.to_owned(),
        row: row.to_owned(),
        column: column.to_owned(),
        value: deserialize_safe(value),
    }
}

pub async fn query(db: &DatabaseConnection, sql: &str, id: Option<&str>) -> Vec<QueryResult> {
    let values: Vec<sea_orm::Value> = id.into_iter().map(Into::into).collect();
    db.query_all_raw(Statement::from_sql_and_values(
        DbBackend::Sqlite,
        sql,
        values,
    ))
    .await
    .unwrap()
}

pub async fn scalar<T: sea_orm::TryGetable>(db: &DatabaseConnection, sql: &str) -> T {
    query(db, sql, None).await[0].try_get_by_index(0).unwrap()
}

/// One cell as the vectors give it, `[typeof, value]`, or `None` when the row does not exist.
/// Names come from the vector file and the tests, never from a peer.
pub async fn cell(db: &DatabaseConnection, table: &str, column: &str, id: &str) -> Option<Json> {
    let sql = format!(r#"SELECT typeof("{column}"), "{column}" FROM "{table}" WHERE id = ?"#);
    let rows = query(db, &sql, Some(id)).await;
    let row = rows.first()?;
    let kind: String = row.try_get_by_index(0).unwrap();
    let value = match kind.as_str() {
        "integer" => json!(row.try_get_by_index::<i64>(1).unwrap()),
        "real" => real(row.try_get_by_index::<f64>(1).unwrap()),
        "text" => json!(row.try_get_by_index::<String>(1).unwrap()),
        _ => Json::Null,
    };
    Some(json!([kind, value]))
}

fn real(number: f64) -> Json {
    if number.is_finite() {
        json!(number)
    } else if number.is_nan() {
        json!({ "nonfinite": "NaN" })
    } else if number > 0.0 {
        json!({ "nonfinite": "Infinity" })
    } else {
        json!({ "nonfinite": "-Infinity" })
    }
}

/// Every number as a float, so `5` from JavaScript equals `5.0` from a REAL column.
pub fn loose(value: &Json) -> Json {
    match value {
        Json::Number(number) => json!(number.as_f64()),
        Json::Array(items) => items.iter().map(loose).collect(),
        Json::Object(map) => map.iter().map(|(k, v)| (k.clone(), loose(v))).collect(),
        other => other.clone(),
    }
}

/// Rows of text columns as JSON objects with the given keys, in the query's order.
pub async fn objects(db: &DatabaseConnection, sql: &str, keys: &[&str]) -> Json {
    let rows = query(db, sql, None).await;
    let rows = rows.iter().map(|row| {
        let cells = keys.iter().enumerate().map(|(index, key)| {
            let text: String = row.try_get_by_index(index).unwrap();
            ((*key).to_owned(), Json::String(text))
        });
        Json::Object(cells.collect())
    });
    rows.collect()
}

pub async fn messages_crdt(db: &DatabaseConnection) -> Json {
    let sql = "SELECT timestamp, dataset, row, column, value, typeof(value) \
               FROM messages_crdt ORDER BY timestamp";
    let keys = [
        "timestamp",
        "dataset",
        "row",
        "column",
        "value",
        "value_type",
    ];
    objects(db, sql, &keys).await
}

pub async fn messages_pending(db: &DatabaseConnection) -> Json {
    let sql = "SELECT dataset, row, column, timestamp, value \
               FROM messages_pending ORDER BY dataset, row, column";
    let keys = ["dataset", "row", "column", "timestamp", "value"];
    objects(db, sql, &keys).await
}

/// The schema as SQLite holds it: every object's name and SQL.
pub async fn schema(db: &DatabaseConnection) -> String {
    let sql = "SELECT group_concat(type || ' ' || name || ' ' || coalesce(sql, ''), char(10)) \
               FROM (SELECT * FROM sqlite_master ORDER BY type, name)";
    scalar(db, sql).await
}

/// Every row of every table but sync's own log and clock, each value as SQLite quotes it.
pub async fn dump(db: &DatabaseConnection) -> BTreeMap<String, Vec<String>> {
    let tables = "SELECT name FROM sqlite_master WHERE type = 'table' \
                  AND name NOT LIKE 'sqlite_%' AND name NOT IN ('messages_crdt', 'messages_clock')";
    let mut out = BTreeMap::new();
    for row in query(db, tables, None).await {
        let table: String = row.try_get_by_index(0).unwrap();
        let columns: String = scalar(
            db,
            &format!(
                r#"SELECT group_concat('quote("' || name || '")', ' || '','' || ') FROM pragma_table_info('{table}')"#
            ),
        )
        .await;
        let sql = format!(r#"SELECT {columns} FROM "{table}""#);
        let mut rows: Vec<String> = query(db, &sql, None)
            .await
            .iter()
            .map(|row| row.try_get_by_index(0).unwrap())
            .collect();
        rows.sort();
        out.insert(table, rows);
    }
    out
}
