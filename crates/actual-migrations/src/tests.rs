use fgbudget_actual_orm::migration;
use sea_orm::sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions, SqliteSynchronous};
use sea_orm::{
    ActiveValue::Set, ConnectionTrait, DatabaseConnection, DbBackend, EntityTrait,
    SqlxSqliteConnector, Statement,
};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::apply::migrate_through;
use crate::js::{parse_int, string_of};
use crate::{
    ADDITIVE_ONLY_CUTOFF, MIGRATIONS, MigrationSet, MigrationSetError, applied_migrations,
    classify, create_default_database, migrate,
};

/// What upstream's own migration code produced; `source` and `notes` in the file say how.
const FIXTURE: &str = include_str!("../../../tests/vectors/budget_schema.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

/// A database file with upstream's default content, on the single connection migrations need.
async fn default_database() -> (TempDir, DatabaseConnection) {
    let dir = tempfile::tempdir().unwrap();
    let options = SqliteConnectOptions::new()
        .filename(dir.path().join("db.sqlite"))
        .create_if_missing(true)
        .synchronous(SqliteSynchronous::Off)
        .foreign_keys(false);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    let db = SqlxSqliteConnector::from_sqlx_sqlite_pool(pool);
    create_default_database(&db).await.unwrap();
    (dir, db)
}

/// Rows as JSON objects, built by SQLite itself so every column keeps its stored type.
async fn rows(db: &DatabaseConnection, select: &str) -> Vec<Value> {
    let sql = format!("SELECT json_group_array(json(line)) FROM ({select})");
    let row = db
        .query_one_raw(Statement::from_string(DbBackend::Sqlite, sql))
        .await
        .unwrap()
        .unwrap();
    let text: String = row.try_get_by_index(0).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Every number as a float, so `16384` from JavaScript equals `16384.0` from a REAL column.
fn loose(value: &Value) -> Value {
    match value {
        Value::Number(number) => json!(number.as_f64()),
        Value::Array(items) => items.iter().map(loose).collect(),
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), loose(v))).collect(),
        other => other.clone(),
    }
}

/// The fixture's random ids are replaced by markers; do the same to rows read back.
fn anonymous(rows: Vec<Value>) -> Value {
    let mut rows = Value::Array(rows);
    for row in rows.as_array_mut().unwrap() {
        row["id"] = json!("<uuid>");
        if !row["dashboard_page_id"].is_null() {
            row["dashboard_page_id"] = json!("<page>");
        }
    }
    rows
}

const DASHBOARD: &str = "SELECT json_object('id', id, 'type', type, 'width', width, 'height', \
    height, 'x', x, 'y', y, 'meta', meta, 'tombstone', tombstone, 'dashboard_page_id', \
    dashboard_page_id) AS line FROM dashboard ORDER BY rowid";
const PAGES: &str = "SELECT json_object('id', id, 'name', name, 'tombstone', tombstone) AS line \
    FROM dashboard_pages ORDER BY rowid";

fn budget_rows(table: &str) -> String {
    format!(
        "SELECT json_object('id', id, 'month', month, 'category', category, 'amount', amount, \
         'carryover', carryover, 'goal', goal, 'long_goal', long_goal) AS line FROM {table} \
         ORDER BY id"
    )
}

#[test]
fn the_list_is_upstreams_in_order() {
    let fixture = fixture();
    let files: Vec<&str> = MIGRATIONS.iter().map(|m| m.file).collect();
    assert_eq!(json!(files), fixture["fresh"]["applied"]);
    assert!(MIGRATIONS.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert!(
        MIGRATIONS
            .iter()
            .all(|m| m.file.starts_with(&m.id.to_string()))
    );
    let additive = MIGRATIONS.iter().filter(|m| m.id > ADDITIVE_ONLY_CUTOFF);
    assert_eq!(additive.count(), 3);
}

#[tokio::test]
async fn the_default_database_is_upstreams() {
    let (_dir, db) = default_database().await;
    let fixture = fixture();
    let master = rows(
        &db,
        "SELECT json_object('type', type, 'name', name, 'tbl_name', tbl_name, 'sql', sql) AS line \
         FROM sqlite_master ORDER BY type, name",
    )
    .await;
    assert_eq!(
        json!(master),
        fixture["fresh"]["default_db"]["sqlite_master"]
    );
    let categories = rows(
        &db,
        "SELECT json_object('id', id, 'name', name, 'is_income', is_income, 'cat_group', \
         cat_group, 'sort_order', sort_order, 'tombstone', tombstone) AS line FROM categories \
         ORDER BY rowid",
    )
    .await;
    let expected = &fixture["fresh"]["default_db"]["rows"]["categories"];
    assert_eq!(loose(&json!(categories)), loose(expected));
    assert!(applied_migrations(&db).await.unwrap().is_empty());
}

#[tokio::test]
async fn migrating_records_each_id_and_is_idempotent() {
    let (_dir, db) = default_database().await;
    let all: Vec<i64> = MIGRATIONS.iter().map(|m| m.id).collect();
    assert_eq!(migrate(&db, None).await.unwrap(), all);
    assert_eq!(applied_migrations(&db).await.unwrap(), all);
    assert!(migrate(&db, None).await.unwrap().is_empty());
}

#[tokio::test]
async fn synced_settings_move_out_of_metadata() {
    let (_dir, db) = default_database().await;
    let fixture = fixture();
    migrate(&db, Some(&fixture["prefs"]["metadata"]))
        .await
        .unwrap();
    let preferences = rows(
        &db,
        "SELECT json_object('id', id, 'value', value) AS line FROM preferences ORDER BY id",
    )
    .await;
    assert_eq!(json!(preferences), fixture["prefs"]["preferences"]);
}

#[tokio::test]
async fn legacy_cells_and_reports_are_carried_forward() {
    let (_dir, db) = default_database().await;
    let fixture = fixture();
    let legacy = &fixture["legacy"];
    let text = |value: &Value| value.as_str().map(str::to_owned);

    migrate_through(&db, None, legacy["seed_cells_after"].as_i64().unwrap())
        .await
        .unwrap();
    for cell in legacy["spreadsheet_cells"].as_array().unwrap() {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO spreadsheet_cells (name, expr, cachedValue) VALUES (?, ?, ?)",
            [
                text(&cell["name"]).into(),
                text(&cell["expr"]).into(),
                text(&cell["cachedValue"]).into(),
            ],
        ))
        .await
        .unwrap();
    }
    migrate_through(&db, None, legacy["seed_reports_after"].as_i64().unwrap())
        .await
        .unwrap();
    for report in legacy["custom_reports_seed"].as_array().unwrap() {
        db.execute_raw(Statement::from_sql_and_values(
            DbBackend::Sqlite,
            "INSERT INTO custom_reports (id, name, tombstone, selected_categories, conditions) \
             VALUES (?, ?, ?, ?, ?)",
            [
                text(&report["id"]).into(),
                text(&report["name"]).into(),
                report["tombstone"].as_i64().into(),
                text(&report["selected_categories"]).into(),
                text(&report["conditions"]).into(),
            ],
        ))
        .await
        .unwrap();
    }
    migrate(&db, None).await.unwrap();

    let expected = &legacy["rows"];
    let read = |select: String| {
        let db = &db;
        async move { json!(rows(db, &select).await) }
    };
    assert_eq!(
        read(budget_rows("zero_budgets")).await,
        expected["zero_budgets"]
    );
    assert_eq!(
        read(budget_rows("reflect_budgets")).await,
        expected["reflect_budgets"]
    );
    assert_eq!(
        read(
            "SELECT json_object('id', id, 'buffered', buffered) AS line FROM zero_budget_months \
              ORDER BY id"
                .to_owned()
        )
        .await,
        expected["zero_budget_months"]
    );
    assert_eq!(
        read(
            "SELECT json_object('id', id, 'note', note) AS line FROM notes ORDER BY id".to_owned()
        )
        .await,
        expected["notes"]
    );
    assert_eq!(
        read(
            "SELECT json_object('id', id, 'selected_categories', selected_categories, \
              'conditions', conditions) AS line FROM custom_reports ORDER BY id"
                .to_owned()
        )
        .await,
        expected["custom_reports"]
    );
    assert_eq!(anonymous(rows(&db, DASHBOARD).await), expected["dashboard"]);
    assert_eq!(
        anonymous(rows(&db, PAGES).await),
        expected["dashboard_pages"]
    );
}

#[tokio::test]
async fn the_renamed_migration_is_rewritten_before_the_check() {
    let (_dir, db) = default_database().await;
    migrate_through(&db, None, 1686139660866).await.unwrap();
    migration::Entity::insert(migration::ActiveModel {
        id: Set(1685375406832),
    })
    .exec_without_returning(&db)
    .await
    .unwrap();
    let applied = migrate(&db, None).await.unwrap();
    assert!(!applied.contains(&1688749527273));
    let all: Vec<i64> = MIGRATIONS.iter().map(|m| m.id).collect();
    assert_eq!(applied_migrations(&db).await.unwrap(), all);
}

#[test]
fn classify_follows_the_clients_rules() {
    let all: Vec<i64> = MIGRATIONS.iter().map(|m| m.id).collect();
    let pre: Vec<i64> = all
        .iter()
        .copied()
        .filter(|&id| id <= ADDITIVE_ONLY_CUTOFF)
        .collect();
    let with = |extra: i64| [all.clone(), vec![extra]].concat();
    let without = |ids: &[i64], gone: i64| -> Vec<i64> {
        ids.iter().copied().filter(|&id| id != gone).collect()
    };

    assert_eq!(classify(&all), Ok(MigrationSet::Current));
    assert_eq!(classify(&[]), Ok(MigrationSet::Behind(all.clone())));
    assert_eq!(
        classify(&all[..10]),
        Ok(MigrationSet::Behind(all[10..].to_vec()))
    );
    assert_eq!(
        classify(&pre),
        Ok(MigrationSet::Behind(all[pre.len()..].to_vec()))
    );
    // Above the cutoff a gap is only a migration still to apply.
    assert_eq!(
        classify(&without(&all, 1783004650757)),
        Ok(MigrationSet::Behind(vec![1783004650757]))
    );
    assert_eq!(
        classify(&with(1799999999999)),
        Ok(MigrationSet::Newer(vec![1799999999999]))
    );
    // An id authored before a known one but shipped later still counts as newer.
    assert_eq!(
        classify(&with(1785000000000)),
        Ok(MigrationSet::Newer(vec![1785000000000]))
    );
    let renamed: Vec<i64> = all
        .iter()
        .map(|&id| {
            if id == 1688749527273 {
                1685375406832
            } else {
                id
            }
        })
        .collect();
    assert_eq!(classify(&renamed), Ok(MigrationSet::Current));

    assert_eq!(
        classify(&with(1700000000000)),
        Err(MigrationSetError::UnknownBeforeCutoff(1700000000000))
    );
    assert_eq!(
        classify(&with(ADDITIVE_ONLY_CUTOFF - 2)),
        Err(MigrationSetError::UnknownBeforeCutoff(
            ADDITIVE_ONLY_CUTOFF - 2
        ))
    );
    assert_eq!(
        classify(&without(&with(1799999999999), 1787013118115)),
        Err(MigrationSetError::MissingBesideUnknown {
            missing: 1787013118115
        })
    );
    assert_eq!(
        classify(&without(&all, 1561751833510)),
        Err(MigrationSetError::MissingBeforeCutoff {
            missing: 1561751833510
        })
    );
    assert_eq!(
        classify(&without(&pre, 1561751833510)),
        Err(MigrationSetError::OutOfOrder {
            expected: 1561751833510,
            found: 1567699552727
        })
    );
}

#[test]
fn javascript_conversions_match() {
    assert_eq!(parse_int("  -42.9"), Some(-42));
    assert_eq!(parse_int("12abc"), Some(12));
    assert_eq!(parse_int("+7"), Some(7));
    assert_eq!(parse_int("0x1f"), Some(31));
    assert_eq!(parse_int("=5000"), None);
    assert_eq!(parse_int(""), None);
    assert_eq!(string_of(&json!([1, null, "a", [2, 3]])), "1,,a,2,3");
    assert_eq!(string_of(&json!({ "a": 1 })), "[object Object]");
    assert_eq!(string_of(&json!(2.0)), "2");
    assert_eq!(string_of(&json!(1.5)), "1.5");
}
