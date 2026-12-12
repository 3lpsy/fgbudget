//! Snapshots of a data directory whose server is open, and a restore from one. The budget
//! and everything in it is invented.

use std::path::Path;

use fgbudget_actual_file::{DB_FILE, Limits, OpenMode, open, unpack};
use fgbudget_actual_queries::{Page, TransactionFilter, transactions};
use fgbudget_backup::{BACKUPS_DIR, BackupError, Source, newest, prune, snapshot};
use fgbudget_bridge_fixtures::{FILE, Home, at};
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_queries::find_file;
use sea_orm::DatabaseConnection;

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn source(home: &Home) -> Source<'_> {
    Source {
        data_dir: home.data_dir(),
        db: &home.db,
    }
}

/// The amounts of a budget's transactions.
async fn amounts(db: &DatabaseConnection) -> Vec<i64> {
    let page = Page {
        limit: 500,
        after: None,
    };
    let found = transactions(db, &TransactionFilter::default(), &page).await;
    found
        .unwrap()
        .transactions
        .iter()
        .map(|row| row.amount)
        .collect()
}

#[tokio::test]
async fn backup_a_snapshot_beside_an_open_server_holds_what_a_restore_needs() {
    let home = Home::new().await;
    home.enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;
    let parent = tempfile::tempdir().unwrap();

    // The server's database and its budget are open the whole time.
    let taken = snapshot(source(&home), parent.path(), at("2026-03-10")).await;
    let taken = taken.unwrap();
    assert_eq!(taken.dir, parent.path().join("20260310T120000Z"));
    assert_eq!((taken.blobs, taken.packed), (1, 1));
    assert!(taken.unpacked.is_empty(), "{:?}", taken.unpacked);
    // Whole, under its final name only, with nothing of the work that built it.
    assert_eq!(names(parent.path()), ["20260310T120000Z"]);
    assert_eq!(names(&taken.dir), ["budgets", "packed", "server.db"]);
    assert_eq!(names(&taken.dir.join("budgets").join(FILE)), ["blob.zip"]);
    assert_eq!(names(&taken.dir.join("packed")), [format!("{FILE}.zip")]);
    let blob = |dir: &Path| std::fs::read(dir.join("budgets").join(FILE).join("blob.zip"));
    assert_eq!(blob(&taken.dir).unwrap(), blob(home.data_dir()).unwrap());
    // The server it was taken from still works.
    assert_eq!(home.transactions().await.len(), 1);

    // The packed copy is the budget as it is now, which the uploaded blob is not.
    let unpacked = tempfile::tempdir().unwrap();
    let zip = std::fs::read(taken.dir.join("packed").join(format!("{FILE}.zip"))).unwrap();
    unpack(&zip, &Limits::default(), unpacked.path())
        .await
        .unwrap();
    let packed = open(&unpacked.path().join(DB_FILE), OpenMode::ReadOnly).await;
    let packed = packed.unwrap();
    assert_eq!(amounts(&packed).await, [-1234]);
    packed.close().await.unwrap();

    // Restore as the documentation says: server.db and budgets/ into an empty directory.
    let restored = tempfile::tempdir().unwrap();
    std::fs::copy(
        taken.dir.join("server.db"),
        restored.path().join("server.db"),
    )
    .unwrap();
    let budget_dir = restored.path().join("budgets").join(FILE);
    std::fs::create_dir_all(&budget_dir).unwrap();
    std::fs::write(budget_dir.join("blob.zip"), blob(&taken.dir).unwrap()).unwrap();
    let db = fgbudget_migrations::connect(&restored.path().join("server.db")).await;
    let db = db.unwrap();
    let file = find_file(&db, FILE).await.unwrap().unwrap();
    let budgets = Registry::new(restored.path(), db.clone());
    let mut lease = budgets.lock(&FileId::parse(FILE).unwrap()).await;
    let now = u64::try_from(at("2026-03-11").timestamp_millis()).unwrap();
    let budget = lease.budget(&file, now).await.unwrap();
    assert_eq!(amounts(budget.db()).await, [-1234]);
}

#[tokio::test]
async fn backup_names_a_budget_it_cannot_pack_and_writes_no_blob_in_its_place() {
    let home = Home::new().await;
    home.enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;
    // The uploaded blob is damaged on disk; the running server works from its live copy.
    let blob = home.data_dir().join("budgets").join(FILE).join("blob.zip");
    std::fs::write(&blob, b"not a budget file").unwrap();
    let parent = tempfile::tempdir().unwrap();

    let taken = snapshot(source(&home), parent.path(), at("2026-03-10")).await;
    let taken = taken.unwrap();
    assert_eq!((taken.blobs, taken.packed), (1, 0));
    assert_eq!(taken.unpacked, [FILE]);
    // Nothing stands in for the packed budget, and no working files are left behind.
    assert!(names(&taken.dir.join("packed")).is_empty());
    assert_eq!(names(&taken.dir.join("budgets").join(FILE)), ["blob.zip"]);
    assert_eq!(home.transactions().await.len(), 1);
}

#[tokio::test]
async fn backup_refuses_a_place_inside_the_data_and_a_directory_that_is_not_one() {
    let home = Home::new().await;
    let data = home.data_dir();
    let moment = at("2026-03-10");
    for inside in [
        data.to_owned(),
        data.join("budgets"),
        data.join("budgets").join("elsewhere").join("deeper"),
        data.join("live"),
    ] {
        let refused = snapshot(source(&home), &inside, moment).await;
        assert!(
            matches!(refused, Err(BackupError::InsideData)),
            "{inside:?}"
        );
    }
    assert_eq!(names(&data.join("budgets")), [FILE]);
    assert!(!data.join("live").exists());

    // The worker's own place inside is allowed, and a second one in the same second is not.
    let own = data.join(BACKUPS_DIR);
    snapshot(source(&home), &own, moment).await.unwrap();
    let again = snapshot(source(&home), &own, moment).await;
    assert!(matches!(again, Err(BackupError::Exists(_))), "{again:?}");
    assert_eq!(names(&own), ["20260310T120000Z"]);

    let empty = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let not_one = Source {
        data_dir: empty.path(),
        db: &home.db,
    };
    let refused = snapshot(not_one, elsewhere.path(), moment).await;
    assert!(
        matches!(refused, Err(BackupError::NotADataDir(_))),
        "{refused:?}"
    );
    assert!(names(elsewhere.path()).is_empty());
}

#[tokio::test]
async fn backup_prune_keeps_the_newest_and_clears_what_an_interrupted_run_left() {
    let parent = tempfile::tempdir().unwrap();
    assert_eq!(newest(parent.path()).await.unwrap(), None);
    assert_eq!(newest(&parent.path().join("absent")).await.unwrap(), None);
    for name in [
        "20260301T120000Z",
        "20260302T120000Z",
        "20260303T120000Z",
        ".20260304T120000Z.partial",
        "notes",
        "20260305",
    ] {
        std::fs::create_dir(parent.path().join(name)).unwrap();
    }
    std::fs::write(parent.path().join("20260306T120000Z"), "a file").unwrap();
    assert_eq!(newest(parent.path()).await.unwrap(), Some(at("2026-03-03")));

    assert_eq!(prune(parent.path(), 2).await.unwrap(), 1);
    let kept = [
        "20260302T120000Z",
        "20260303T120000Z",
        "20260305",
        "20260306T120000Z",
        "notes",
    ];
    assert_eq!(names(parent.path()), kept);
    assert_eq!(prune(parent.path(), 2).await.unwrap(), 0);
    assert_eq!(prune(&parent.path().join("absent"), 2).await.unwrap(), 0);
}
