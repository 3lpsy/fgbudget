use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use serde_json::{Map, Value as Json, json};

use super::Labels;

/// Every table a step can touch, as the generator dumps them.
pub const TABLES: [&str; 11] = [
    "accounts",
    "payees",
    "payee_mapping",
    "category_groups",
    "categories",
    "category_mapping",
    "transactions",
    "zero_budgets",
    "zero_budget_months",
    "notes",
    "rules",
];

async fn query(db: &DatabaseConnection, sql: String) -> Vec<sea_orm::QueryResult> {
    db.query_all_raw(Statement::from_string(DbBackend::Sqlite, sql))
        .await
        .unwrap()
}

/// Every row of `table` as the generator writes it: ids as labels, sorted by id.
pub async fn dump(db: &DatabaseConnection, labels: &Labels, table: &str) -> Vec<Json> {
    let info = format!("SELECT name FROM pragma_table_info('{table}') ORDER BY cid");
    let columns: Vec<String> = query(db, info)
        .await
        .iter()
        .map(|row| row.try_get_by_index(0).unwrap())
        .collect();
    let select = columns
        .iter()
        .map(|c| format!(r#"typeof("{c}"), "{c}""#))
        .collect::<Vec<_>>()
        .join(", ");
    let mut rows = Vec::new();
    for row in query(db, format!(r#"SELECT {select} FROM "{table}""#)).await {
        let mut object = Map::new();
        for (index, column) in columns.iter().enumerate() {
            let kind: String = row.try_get_by_index(index * 2).unwrap();
            let at = index * 2 + 1;
            let value = match kind.as_str() {
                "integer" => json!(row.try_get_by_index::<i64>(at).unwrap()),
                "real" => json!(row.try_get_by_index::<f64>(at).unwrap()),
                "text" => json!(labels.apply(&row.try_get_by_index::<String>(at).unwrap())),
                _ => Json::Null,
            };
            object.insert(column.clone(), value);
        }
        rows.push(Json::Object(object));
    }
    rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    rows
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
