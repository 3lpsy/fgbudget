use std::time::Duration;

use sea_orm::sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sea_orm::sqlx::{Pool, Row, Sqlite};

use crate::tuning::tuned_with;
use crate::{Synchronous, Tuning};

async fn pragma(pool: &Pool<Sqlite>, statement: &'static str) -> i64 {
    let row = sea_orm::sqlx::query(statement)
        .fetch_one(pool)
        .await
        .unwrap();
    row.get(0)
}

#[tokio::test]
async fn a_connection_is_opened_with_the_tuning_it_was_given() {
    let dir = tempfile::tempdir().unwrap();
    let tuning = Tuning {
        synchronous: Synchronous::Normal,
        cache_mib: 3,
        mmap_mib: 2,
        busy_timeout: Duration::from_millis(1_500),
    };
    let options = SqliteConnectOptions::new()
        .filename(dir.path().join("tuned.sqlite"))
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(tuned_with(options, tuning))
        .await
        .unwrap();
    assert_eq!(pragma(&pool, "PRAGMA synchronous").await, 1);
    assert_eq!(pragma(&pool, "PRAGMA cache_size").await, -3 * 1024);
    assert_eq!(pragma(&pool, "PRAGMA mmap_size").await, 2 * 1024 * 1024);
    assert_eq!(pragma(&pool, "PRAGMA temp_store").await, 2);
    assert_eq!(pragma(&pool, "PRAGMA busy_timeout").await, 1_500);

    let defaults = Tuning::default();
    assert_eq!(defaults.synchronous, Synchronous::Full);
    assert_eq!((defaults.cache_mib, defaults.mmap_mib), (8, 0));
}
