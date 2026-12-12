use crate::{Area, FileId, FileStore};

fn id(value: &str) -> FileId {
    FileId::parse(value).unwrap()
}

#[test]
fn an_id_that_could_leave_the_store_is_not_a_file_id() {
    let long = "a".repeat(129);
    let refused = [
        "",
        ".",
        "..",
        "../etc",
        "a/b",
        "a\\b",
        "a.b",
        "a b",
        "a\0b",
        "budget@2026",
        "\u{e9}",
        long.as_str(),
    ];
    for value in refused {
        assert!(FileId::parse(value).is_err(), "{value:?}");
    }
    let uuid = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e01";
    for value in [uuid, "A_b-9", &"a".repeat(128)] {
        assert_eq!(id(value).as_str(), value);
    }
}

#[tokio::test]
async fn a_blob_is_replaced_whole_and_leaves_no_temporary_file() {
    let data = tempfile::tempdir().unwrap();
    let store = FileStore::new(data.path());
    let file = id("file-1");
    assert_eq!(store.read_blob(&file).await.unwrap(), None);
    store.write_blob(&file, b"first").await.unwrap();
    store.write_blob(&file, b"second").await.unwrap();
    assert_eq!(store.read_blob(&file).await.unwrap().unwrap(), b"second");
    assert_eq!(store.read_blob(&id("file-2")).await.unwrap(), None);
    let dir = data.path().join("budgets").join("file-1");
    let names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["blob.zip"]);
}

#[tokio::test]
async fn staging_becomes_the_live_copy_and_working_directories_start_empty() {
    let data = tempfile::tempdir().unwrap();
    let store = FileStore::new(data.path());
    let file = id("file-1");
    assert!(!store.has_live(&file, "db.sqlite").await.unwrap());
    let staging = store.fresh(&file, Area::Staging).await.unwrap();
    std::fs::write(staging.join("db.sqlite"), b"new").unwrap();
    store.promote_staging(&file).await.unwrap();
    assert!(store.has_live(&file, "db.sqlite").await.unwrap());
    assert!(!staging.exists());

    // A second promotion replaces the live copy; leftovers of an interrupted run are dropped.
    let staging = store.fresh(&file, Area::Staging).await.unwrap();
    std::fs::write(staging.join("leftover"), b"x").unwrap();
    let staging = store.fresh(&file, Area::Staging).await.unwrap();
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
    std::fs::write(staging.join("db.sqlite"), b"newer").unwrap();
    store.promote_staging(&file).await.unwrap();
    let live = store.live_dir(&file).join("db.sqlite");
    assert_eq!(std::fs::read(live).unwrap(), b"newer");

    let scratch = store.fresh(&file, Area::Scratch).await.unwrap();
    store.discard(&file, Area::Scratch).await.unwrap();
    store.discard(&file, Area::Scratch).await.unwrap();
    assert!(!scratch.exists());

    // Parts beside each other stay apart; a leftover part is emptied when its number returns.
    let first = store.fresh_part(&file, Area::Scratch, 1).await.unwrap();
    let second = store.fresh_part(&file, Area::Scratch, 2).await.unwrap();
    assert_ne!(first, second);
    std::fs::write(first.join("leftover"), b"x").unwrap();
    let first = store.fresh_part(&file, Area::Scratch, 1).await.unwrap();
    assert_eq!(std::fs::read_dir(&first).unwrap().count(), 0);
    store.discard_part(&file, Area::Scratch, 1).await.unwrap();
    assert!(!first.exists() && second.exists());
    store.discard(&file, Area::Scratch).await.unwrap();
    assert!(!second.exists());
    store.remove_live(&file).await.unwrap();
    assert!(!store.has_live(&file, "db.sqlite").await.unwrap());
}
