//! Packing for download, unpacking an upload, and what an upload is refused for.

use std::io::Cursor;
use std::path::Path;

use crate::support::{scalar, zip_of};
use fgbudget_actual_file::{
    BudgetFileError, DB_FILE, Limits, METADATA_FILE, Metadata, OpenMode, UnpackError, Unpacked,
    clear_cache, create, open, pack, pack_dir, unpack,
};
use fgbudget_actual_migrations::{MigrationSet, MigrationSetError};
use sea_orm::ConnectionTrait;

/// A new budget's database bytes and metadata, optionally changed by `sql` first.
async fn budget(sql: Option<&str>) -> (Vec<u8>, Metadata) {
    let dir = tempfile::tempdir().unwrap();
    let metadata = Metadata::new("my-budget-1a2b3c4", "My Budget");
    let db = create(dir.path(), &metadata).await.unwrap();
    if let Some(sql) = sql {
        db.execute_unprepared(sql).await.unwrap();
    }
    db.close().await.unwrap();
    (std::fs::read(dir.path().join(DB_FILE)).unwrap(), metadata)
}

async fn refusal(zip: &[u8], limits: &Limits) -> UnpackError {
    let dir = tempfile::tempdir().unwrap();
    let error = unpack(zip, limits, dir.path()).await.unwrap_err();
    assert!(!dir.path().join(DB_FILE).exists());
    assert!(!dir.path().join(METADATA_FILE).exists());
    match error {
        BudgetFileError::Unpack(error) => error,
        other => panic!("not a refusal: {other}"),
    }
}

async fn accepted(zip: &[u8], dir: &Path) -> Unpacked {
    unpack(zip, &Limits::default(), dir).await.unwrap()
}

#[tokio::test]
async fn pack_then_unpack_round_trips() {
    let source = tempfile::tempdir().unwrap();
    let mut metadata = Metadata::new("my-budget-1a2b3c4", "My Budget");
    metadata.extra.insert(
        "futureKey".to_owned(),
        serde_json::json!({ "kept": [1, 2] }),
    );
    let db = create(source.path(), &metadata).await.unwrap();
    db.execute_unprepared("INSERT INTO kvcache (key, value) VALUES ('k', 'v')")
        .await
        .unwrap();
    clear_cache(&db).await.unwrap();
    db.close().await.unwrap();

    let zip = pack_dir(source.path()).await.unwrap();
    assert_eq!(zip, pack_dir(source.path()).await.unwrap());
    let mut archive = zip::ZipArchive::new(Cursor::new(zip.as_slice())).unwrap();
    let names: Vec<String> = (0..archive.len())
        .map(|index| archive.by_index(index).unwrap().name().to_owned())
        .collect();
    assert_eq!(names, [DB_FILE, METADATA_FILE]);

    let target = tempfile::tempdir().unwrap();
    let unpacked = accepted(&zip, target.path()).await;
    assert_eq!(unpacked.migrations, MigrationSet::Current);
    let expected = Metadata {
        reset_clock: Some(true),
        ..metadata
    };
    assert_eq!(unpacked.metadata, expected);
    assert_eq!(Metadata::read(target.path()).await.unwrap(), expected);
    assert_eq!(
        std::fs::read(target.path().join(DB_FILE)).unwrap(),
        std::fs::read(source.path().join(DB_FILE)).unwrap()
    );

    let db = open(&target.path().join(DB_FILE), OpenMode::ReadOnly)
        .await
        .unwrap();
    assert_eq!(scalar::<i64>(&db, "SELECT count(*) FROM kvcache").await, 0);
    assert!(db.execute_unprepared("DELETE FROM notes").await.is_err());
    db.close().await.unwrap();
    let db = open(&target.path().join(DB_FILE), OpenMode::ReadWrite)
        .await
        .unwrap();
    assert_eq!(scalar::<String>(&db, "PRAGMA journal_mode").await, "delete");
    db.execute_unprepared("DELETE FROM notes").await.unwrap();
}

#[tokio::test]
async fn metadata_keeps_what_it_does_not_know() {
    let text = br#"{"id":"b-1","budgetName":"B","encryptKeyId":null,"groupId":"g","zeta":1,"alpha":{"x":null}}"#;
    let metadata = Metadata::from_slice(text).unwrap();
    assert_eq!(metadata.group_id.as_deref(), Some("g"));
    assert_eq!(metadata.encrypt_key_id, None);
    assert_eq!(
        String::from_utf8(metadata.to_vec().unwrap()).unwrap(),
        r#"{"id":"b-1","budgetName":"B","groupId":"g","alpha":{"x":null},"zeta":1}"#
    );
    assert!(Metadata::from_slice(br#"{"budgetName":"no id"}"#).is_err());
    assert!(Metadata::from_slice(br#"{"id":""}"#).is_err());
    assert!(Metadata::from_slice(b"[]").is_err());
}

#[tokio::test]
async fn unsafe_and_unexpected_entries_are_refused() {
    let (db, metadata) = budget(None).await;
    let meta = metadata.to_vec().unwrap();
    let limits = Limits::default();
    for name in [
        "../db.sqlite",
        "a/../../x",
        "/etc/x",
        "C:x",
        "a\\b",
        "nul\0x",
    ] {
        let zip = zip_of(&[(DB_FILE, &db), (METADATA_FILE, &meta), (name, b"x")]);
        assert_eq!(
            refusal(&zip, &limits).await,
            UnpackError::UnsafeEntryName,
            "{name:?}"
        );
    }
    for name in [
        "notes.txt",
        "budget/db.sqlite",
        "db.sqlite-wal",
        "DB.SQLITE",
    ] {
        let zip = zip_of(&[(DB_FILE, &db), (METADATA_FILE, &meta), (name, b"x")]);
        assert_eq!(
            refusal(&zip, &limits).await,
            UnpackError::UnexpectedEntry,
            "{name:?}"
        );
    }
    let zip = zip_of(&[(METADATA_FILE, &meta)]);
    assert_eq!(
        refusal(&zip, &limits).await,
        UnpackError::MissingEntry(DB_FILE)
    );
    let zip = zip_of(&[(DB_FILE, &db)]);
    assert_eq!(
        refusal(&zip, &limits).await,
        UnpackError::MissingEntry(METADATA_FILE)
    );
    assert_eq!(
        refusal(b"not a zip at all", &limits).await,
        UnpackError::NotZip
    );
}

#[tokio::test]
async fn oversize_uploads_are_refused() {
    let (db, metadata) = budget(None).await;
    let zip = pack(&db, &metadata).unwrap();
    let size = db.len() as u64;
    let roomy = Limits::default();
    let cases = [
        Limits {
            archive: zip.len() as u64 - 1,
            ..roomy
        },
        Limits {
            entry: size - 1,
            ..roomy
        },
        Limits {
            total: size,
            ..roomy
        },
    ];
    for limits in cases {
        assert_eq!(
            refusal(&zip, &limits).await,
            UnpackError::TooLarge,
            "{limits:?}"
        );
    }
    let exact = Limits {
        archive: zip.len() as u64,
        entry: size,
        total: size + 4096,
    };
    let dir = tempfile::tempdir().unwrap();
    unpack(&zip, &exact, dir.path()).await.unwrap();
}

/// The zip with its first entry's recorded CRC-32 changed: reading that entry to its end fails.
fn with_first_crc_wrong(mut zip: Vec<u8>) -> Vec<u8> {
    for (signature, offset) in [(*b"PK\x03\x04", 14), (*b"PK\x01\x02", 16)] {
        let start = zip.windows(4).position(|window| *window == signature);
        zip[start.unwrap() + offset] ^= 0xff;
    }
    zip
}

#[tokio::test]
async fn a_database_is_judged_by_its_header_before_the_rest_is_inflated() {
    let (_, metadata) = budget(None).await;
    let meta = metadata.to_vec().unwrap();
    // Read to its end, this entry would fail its checksum: its header alone refuses it.
    let zip = with_first_crc_wrong(zip_of(&[(DB_FILE, &[b'x'; 4096]), (METADATA_FILE, &meta)]));
    assert_eq!(
        refusal(&zip, &Limits::default()).await,
        UnpackError::NotSqlite
    );
}

#[tokio::test]
async fn metadata_past_a_few_kilobytes_is_refused() {
    let (db, mut metadata) = budget(None).await;
    let padding = serde_json::json!("x".repeat(70 * 1024));
    metadata.extra.insert("padding".to_owned(), padding);
    let zip = zip_of(&[(DB_FILE, &db), (METADATA_FILE, &metadata.to_vec().unwrap())]);
    assert_eq!(
        refusal(&zip, &Limits::default()).await,
        UnpackError::TooLarge
    );
}

#[tokio::test]
async fn payloads_that_are_not_a_budget_database_are_refused() {
    let (db, metadata) = budget(None).await;
    let meta = metadata.to_vec().unwrap();
    let limits = Limits::default();
    let with_db = |db: &[u8]| zip_of(&[(DB_FILE, db), (METADATA_FILE, &meta)]);

    let text = vec![b'x'; 4096];
    assert_eq!(
        refusal(&with_db(&text), &limits).await,
        UnpackError::NotSqlite
    );
    assert_eq!(
        refusal(&with_db(b""), &limits).await,
        UnpackError::NotSqlite
    );

    let mut wal = db.clone();
    wal[18..20].copy_from_slice(&[2, 2]);
    assert_eq!(
        refusal(&with_db(&wal), &limits).await,
        UnpackError::WalJournal
    );

    let mut torn = db.clone();
    torn.truncate(4096 * 3);
    assert_eq!(
        refusal(&with_db(&torn), &limits).await,
        UnpackError::CorruptDatabase
    );

    let (other, _) = budget(Some("DROP TABLE __migrations__")).await;
    assert_eq!(
        refusal(&with_db(&other), &limits).await,
        UnpackError::NotBudget
    );
}

#[tokio::test]
async fn migration_sets_are_judged_as_a_client_would() {
    let limits = Limits::default();
    let (db, metadata) = budget(Some(
        "INSERT INTO __migrations__ (id) VALUES (1700000000000)",
    ))
    .await;
    assert_eq!(
        refusal(&pack(&db, &metadata).unwrap(), &limits).await,
        UnpackError::Migrations(MigrationSetError::UnknownBeforeCutoff(1700000000000))
    );
    let (db, metadata) = budget(Some("DELETE FROM __migrations__ WHERE id = 1561751833510")).await;
    assert!(matches!(
        refusal(&pack(&db, &metadata).unwrap(), &limits).await,
        UnpackError::Migrations(MigrationSetError::MissingBeforeCutoff { .. })
    ));

    let (db, metadata) = budget(Some(
        "INSERT INTO __migrations__ (id) VALUES (1799999999999)",
    ))
    .await;
    let dir = tempfile::tempdir().unwrap();
    let unpacked = accepted(&pack(&db, &metadata).unwrap(), dir.path()).await;
    assert_eq!(
        unpacked.migrations,
        MigrationSet::Newer(vec![1799999999999])
    );
}

#[tokio::test]
async fn encrypted_or_broken_metadata_is_refused() {
    let (db, mut metadata) = budget(None).await;
    let limits = Limits::default();
    metadata.encrypt_key_id = Some("0d6c1a52-key".to_owned());
    let zip = pack(&db, &metadata).unwrap();
    assert_eq!(refusal(&zip, &limits).await, UnpackError::Encrypted);

    for meta in [
        &b"{not json"[..],
        br#"{"budgetName":"no id"}"#,
        br#"{"id":7}"#,
    ] {
        let zip = zip_of(&[(DB_FILE, &db), (METADATA_FILE, meta)]);
        assert_eq!(refusal(&zip, &limits).await, UnpackError::InvalidMetadata);
    }
}
