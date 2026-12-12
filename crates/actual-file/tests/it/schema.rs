//! A budget this crate creates against the one upstream's own code creates.

use std::collections::HashSet;

use crate::support::{loose, rows, scalar, table};
use fgbudget_actual_file::{Metadata, VIEW_SCRIPT, create, ensure_views, view_hash};
use serde_json::{Value, json};

/// Upstream's `migrate()` and `updateViews` over its default database; the file says how.
const SCHEMA: &str = include_str!("../../../../tests/vectors/budget_schema.json");
const VIEWS: &str = include_str!("../../../../tests/vectors/budget_views.json");

#[tokio::test]
async fn a_new_budget_is_the_one_a_client_builds() {
    let fixture: Value = serde_json::from_str(SCHEMA).unwrap();
    let fresh = &fixture["fresh"];
    let dir = tempfile::tempdir().unwrap();
    let db = create(dir.path(), &Metadata::new("fresh", "Fresh"))
        .await
        .unwrap();

    let master = rows(
        &db,
        "SELECT json_object('type', type, 'name', name, 'tbl_name', tbl_name, 'sql', sql) AS line \
         FROM sqlite_master ORDER BY type, name",
    )
    .await;
    let (ours, theirs) = (
        master.as_array().unwrap(),
        fresh["sqlite_master"].as_array().unwrap(),
    );
    for (ours, theirs) in ours.iter().zip(theirs) {
        assert_eq!(ours, theirs);
    }
    assert_eq!(ours.len(), theirs.len());

    for (pragma, expected) in fresh["pragma"].as_object().unwrap() {
        let sql = format!("SELECT CAST({pragma} AS TEXT) FROM pragma_{pragma}");
        let ours: String = scalar(&db, &sql).await;
        let expected = expected
            .as_str()
            .map_or_else(|| expected.to_string(), str::to_owned);
        assert_eq!(ours, expected, "pragma {pragma}");
    }

    for (name, expected) in fresh["row_counts"].as_object().unwrap() {
        let count: i64 = scalar(&db, &format!("SELECT count(*) FROM \"{name}\"")).await;
        assert_eq!(json!(count), *expected, "rows in {name}");
    }

    let expected = &fresh["rows"];
    for name in [
        "__migrations__",
        "__meta__",
        "preferences",
        "category_groups",
        "categories",
        "category_mapping",
    ] {
        assert_eq!(
            loose(&table(&db, name).await),
            loose(&expected[name]),
            "{name}"
        );
    }

    let statistics = rows(
        &db,
        "SELECT json_object('tbl', tbl, 'idx', idx, 'stat', stat) AS line FROM sqlite_stat1 \
         ORDER BY tbl, idx",
    )
    .await;
    assert_eq!(statistics, expected["sqlite_stat1"]);

    // Ids are random, as in the client: compare the rest, then that they are distinct UUIDs and
    // that every widget sits on the one page.
    let mut pages = table(&db, "dashboard_pages").await;
    let page = pages[0]["id"].as_str().unwrap().to_owned();
    pages[0]["id"] = json!("<uuid>");
    assert_eq!(pages, expected["dashboard_pages"]);
    let mut widgets = table(&db, "dashboard").await;
    let mut ids = HashSet::new();
    for widget in widgets.as_array_mut().unwrap() {
        let id = widget["id"].as_str().unwrap().to_owned();
        assert_eq!((id.len(), id.matches('-').count()), (36, 4));
        assert!(ids.insert(id));
        assert_eq!(widget["dashboard_page_id"], json!(page));
        widget["id"] = json!("<uuid>");
        widget["dashboard_page_id"] = json!("<page>");
    }
    assert_eq!(widgets, expected["dashboard"]);
}

#[tokio::test]
async fn the_view_script_and_its_hash_are_the_clients() {
    let vector: Value = serde_json::from_str(VIEWS).unwrap();
    assert_eq!(json!(VIEW_SCRIPT), vector["sql"]);
    assert_eq!(json!(view_hash()), vector["md5"]);

    let dir = tempfile::tempdir().unwrap();
    let db = create(dir.path(), &Metadata::new("views", "Views"))
        .await
        .unwrap();
    let stored: String = scalar(&db, "SELECT value FROM __meta__ WHERE key = 'view-hash'").await;
    assert_eq!(json!(stored), vector["md5"]);
    assert!(!ensure_views(&db).await.unwrap());
}
