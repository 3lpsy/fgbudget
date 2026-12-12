//! Helpers the integration tests share.
#![allow(dead_code)]

use std::io::{Cursor, Write};

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// Rows as JSON objects, built by SQLite itself so every column keeps its stored type. `select`
/// yields one `line` column of JSON text per row.
pub async fn rows(db: &DatabaseConnection, select: &str) -> Value {
    let sql = format!("SELECT json_group_array(json(line)) FROM ({select})");
    let text: String = scalar(db, &sql).await;
    serde_json::from_str(&text).unwrap()
}

/// Every column of a table, in rowid order.
pub async fn table(db: &DatabaseConnection, name: &str) -> Value {
    let columns: String = scalar(
        db,
        &format!(
            "SELECT group_concat(quote(name) || ', ' || '\"' || name || '\"', ', ') \
             FROM pragma_table_info('{name}')"
        ),
    )
    .await;
    let select = format!("SELECT json_object({columns}) AS line FROM \"{name}\" ORDER BY rowid");
    rows(db, &select).await
}

pub async fn scalar<T>(db: &DatabaseConnection, sql: &str) -> T
where
    T: sea_orm::TryGetable,
{
    db.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql))
        .await
        .unwrap()
        .unwrap()
        .try_get_by_index(0)
        .unwrap()
}

/// Every number as a float, so `16384` from JavaScript equals `16384.0` from a REAL column.
pub fn loose(value: &Value) -> Value {
    match value {
        Value::Number(number) => json!(number.as_f64()),
        Value::Array(items) => items.iter().map(loose).collect(),
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), loose(v))).collect(),
        other => other.clone(),
    }
}

/// A zip of the given entries, stored uncompressed, with no rule applied to their names.
pub fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
