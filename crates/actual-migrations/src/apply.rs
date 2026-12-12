use fgbudget_actual_orm::migration;
use sea_orm::{
    ActiveValue::Set, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait, QueryOrder,
};
use serde_json::Value;

use crate::code;
use crate::error::MigrateError;
use crate::list::{MIGRATIONS, RENAMED_MIGRATION};
use crate::migration::Change;
use crate::set::classify;

/// The tables and seed rows of upstream's `default-db.sqlite`, the file every new budget starts as.
const DEFAULT_DATABASE: &str = include_str!("../sql/default-db.sql");

/// Fills an empty database with upstream's default one: no migration applied, the stock category
/// groups and categories in place.
pub async fn create_default_database(db: &DatabaseConnection) -> Result<(), DbErr> {
    db.execute_unprepared(DEFAULT_DATABASE).await.map(|_| ())
}

/// The ids in `__migrations__`, ascending.
pub async fn applied_migrations(db: &DatabaseConnection) -> Result<Vec<i64>, DbErr> {
    let rows = migration::Entity::find()
        .order_by_asc(migration::Column::Id)
        .all(db)
        .await?;
    Ok(rows.into_iter().map(|row| row.id).collect())
}

/// Brings a budget database up to the mirrored release as a client would on load, and returns the
/// ids applied now. `metadata` is the file's `metadata.json`, which one migration reads.
///
/// `db` must hold a single connection: upstream's scripts open and commit their own transactions.
pub async fn migrate(
    db: &DatabaseConnection,
    metadata: Option<&Value>,
) -> Result<Vec<i64>, MigrateError> {
    migrate_through(db, metadata, i64::MAX).await
}

/// `migrate`, stopping after the migration `last`.
pub(crate) async fn migrate_through(
    db: &DatabaseConnection,
    metadata: Option<&Value>,
    last: i64,
) -> Result<Vec<i64>, MigrateError> {
    rewrite_renamed(db).await?;
    let applied = applied_migrations(db).await?;
    classify(&applied)?;

    let mut done = Vec::new();
    let pending = MIGRATIONS
        .iter()
        .filter(|m| m.id <= last && !applied.contains(&m.id));
    for migration in pending {
        match migration.change {
            Change::Sql(sql) => {
                db.execute_unprepared(sql).await?;
            }
            Change::Code(code) => code::run(code, migration.id, db, metadata).await?,
        }
        record(db, migration.id).await?;
        done.push(migration.id);
    }
    Ok(done)
}

async fn record(db: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    migration::Entity::insert(migration::ActiveModel { id: Set(id) })
        .exec_without_returning(db)
        .await
        .map(|_| ())
}

async fn rewrite_renamed(db: &DatabaseConnection) -> Result<(), DbErr> {
    let (old, new) = RENAMED_MIGRATION;
    let removed = migration::Entity::delete_by_id(old).exec(db).await?;
    if removed.rows_affected > 0 {
        record(db, new).await?;
    }
    Ok(())
}
