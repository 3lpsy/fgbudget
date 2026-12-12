//! Budgets on disk for the registry tests: a data directory, its server database and an owner.

use std::path::Path;

use fgbudget_actual_file::{Metadata, create, pack_dir};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::user::Role;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{NewFile, NewUser, insert_file, insert_user};
use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;

/// 2026-03-05T14:22:07.123Z.
pub const NOW: u64 = 1_772_720_527_123;

/// A new, empty budget as the zip a client would upload.
pub async fn blob(dir: &Path, name: &str) -> Vec<u8> {
    let dir = dir.join(name);
    let db = create(&dir, &Metadata::new(name, "Invented"))
        .await
        .unwrap();
    db.close().await.unwrap();
    pack_dir(&dir).await.unwrap()
}

pub async fn uploaded(
    registry: &Registry,
    db: &DbConnection,
    owner: &str,
    id: &str,
) -> file::Model {
    let scratch = tempfile::tempdir().unwrap();
    let zip = blob(scratch.path(), id).await;
    let new = NewFile {
        id: id.to_owned(),
        group_id: format!("group-{id}"),
        sync_version: Some(2),
        name: "Invented".to_owned(),
        owner_id: owner.to_owned(),
    };
    let file = insert_file(db, new).await.unwrap();
    let mut lease = registry.lock(&FileId::parse(id).unwrap()).await;
    let staged = lease.stage(&zip).await.unwrap();
    lease.store_blob(&zip).await.unwrap();
    let group_id = file.group_id.as_deref().unwrap();
    let rebuilt = lease.install(staged, group_id, NOW).await.unwrap();
    assert!(rebuilt.is_consistent());
    file
}

pub fn account(id: &str) -> Change {
    Change::Insert {
        table: "accounts".to_owned(),
        id: id.to_owned(),
        columns: vec![
            ("name".to_owned(), Value::String("Savings".to_owned())),
            ("offbudget".to_owned(), Value::Number(0.0)),
        ],
    }
}

/// A data directory with its server database, a registry over both and the owner's id.
pub async fn home() -> (tempfile::TempDir, DbConnection, Registry, String) {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let owner = NewUser {
        user_name: "ada".to_owned(),
        display_name: None,
        role: Role::Admin,
        enabled: true,
        is_owner: true,
    };
    let owner = insert_user(&db, owner).await.unwrap();
    let registry = Registry::new(data.path(), db.clone());
    (data, db, registry, owner.id)
}
