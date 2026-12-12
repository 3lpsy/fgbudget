use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};
use fgbudget_file_store::{Area, FileId, FileStore};
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_queries::{list_synced_files, snapshot_database};
use fgbudget_utils::error_chain;
use tokio::fs;

use crate::BackupError;
use crate::names::{name_of, partial_of, remove_partials};
use crate::place::ensure_outside;

const DATABASE_FILE: &str = "server.db";
const BUDGETS_DIR: &str = "budgets";
const BLOB_FILE: &str = "blob.zip";
/// Beside `budgets/` in a snapshot: each budget as a client would download it now.
const PACKED_DIR: &str = "packed";
/// How often a snapshot is started over because a budget was uploaded while it was copied.
const ATTEMPTS: usize = 3;

/// The data directory to copy and its open database. No lock is taken on either: SQLite
/// gives the database copy from one read transaction, and a blob is only ever replaced whole.
#[derive(Debug, Clone, Copy)]
pub struct Source<'a> {
    pub data_dir: &'a Path,
    pub db: &'a DbConnection,
}

/// A snapshot that was written whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub dir: PathBuf,
    /// Budgets whose uploaded blob was copied.
    pub blobs: usize,
    /// Budgets packed with every change the server holds.
    pub packed: usize,
    /// Budgets that could not be packed. Their blob and their log are in the snapshot, and
    /// nothing stands in `packed/` for them: a restore rebuilds them, or says why it cannot.
    pub unpacked: Vec<String>,
}

/// What packing the budgets of a snapshot came to.
struct Packed {
    packed: usize,
    unpacked: Vec<String>,
}

/// Every blob under a data directory: the budget, its size and when it was written.
type Blobs = Vec<(String, u64, SystemTime)>;

async fn blobs(data_dir: &Path) -> Result<Blobs, std::io::Error> {
    let mut entries = match fs::read_dir(data_dir.join(BUDGETS_DIR)).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let blob = fs::metadata(entry.path().join(BLOB_FILE)).await;
        if let (Ok(_), Ok(blob)) = (FileId::parse(&name), blob) {
            found.push((name, blob.len(), blob.modified()?));
        }
    }
    found.sort();
    Ok(found)
}

/// Packs every synced budget of a snapshot from the snapshot itself: its blob with the whole
/// log of its `server.db` applied, as a restored server would rebuild it. The working copy
/// this makes is removed again, so `budgets/` holds blobs only. A budget that cannot be packed
/// is named and left out, never written as its bare blob.
async fn pack(db: &DbConnection, dir: &Path, at: DateTime<Utc>) -> Result<Packed, BackupError> {
    let write = || BackupError::io("could not write a packed budget");
    let now = u64::try_from(at.timestamp_millis()).unwrap_or_default();
    let registry = Registry::new(dir, db.clone());
    let store = FileStore::new(dir);
    let packed_dir = dir.join(PACKED_DIR);
    fs::create_dir_all(&packed_dir).await.map_err(write())?;
    let mut done = Packed {
        packed: 0,
        unpacked: Vec::new(),
    };
    for file in list_synced_files(db).await? {
        let Ok(id) = FileId::parse(&file.id) else {
            continue;
        };
        let failed = |source| BackupError::Pack {
            file_id: file.id.clone(),
            source,
        };
        let mut lease = registry.lock(&id).await;
        let bytes = lease.download_whole(&file, now).await;
        lease.discard_live().await.map_err(failed)?;
        // A copy that failed to build may have left its working directories behind.
        for area in [Area::Staging, Area::Scratch] {
            store.discard(&id, area).await.map_err(write())?;
        }
        match bytes {
            Ok(Some(bytes)) => {
                let path = packed_dir.join(format!("{id}.zip"));
                fs::write(&path, bytes).await.map_err(write())?;
                done.packed += 1;
            }
            // Nothing is stored for it, so there is nothing a client could download.
            Ok(None) => {}
            Err(error) => {
                let error = error_chain(&error);
                tracing::error!(budget_id = %file.id, %error, "a budget was not packed");
                done.unpacked.push(file.id.clone());
            }
        }
    }
    Ok(done)
}

/// One attempt, into an empty directory. None when a blob changed underneath it.
async fn build(
    source: Source<'_>,
    dir: &Path,
    at: DateTime<Utc>,
) -> Result<Option<(usize, Packed)>, BackupError> {
    let read = || BackupError::io("could not read the budgets");
    let copy = || BackupError::io("could not copy a budget's blob");
    let before = blobs(source.data_dir).await.map_err(read())?;
    let database = dir.join(DATABASE_FILE);
    snapshot_database(source.db, &database).await?;
    let (from, to) = (FileStore::new(source.data_dir), FileStore::new(dir));
    for (name, _, _) in &before {
        let Ok(id) = FileId::parse(name) else {
            continue;
        };
        if let Some(bytes) = from.read_blob(&id).await.map_err(copy())? {
            to.write_blob(&id, &bytes).await.map_err(copy())?;
        }
    }
    if blobs(source.data_dir).await.map_err(read())? != before {
        return Ok(None);
    }
    let copied = fgbudget_migrations::open_existing(&database).await?;
    let packed = pack(&copied, dir, at).await;
    copied.close().await?;
    Ok(Some((before.len(), packed?)))
}

/// Writes a snapshot of the data directory as `<parent>/<UTC second>/`: `server.db`,
/// `budgets/<id>/blob.zip` and `packed/<id>.zip`. It is built under a hidden name and renamed
/// when whole, so a snapshot that is there is complete. Safe beside a running server.
pub async fn snapshot(
    source: Source<'_>,
    parent: &Path,
    at: DateTime<Utc>,
) -> Result<Snapshot, BackupError> {
    let make = || BackupError::io("could not write the snapshot directory");
    let has_database = fs::try_exists(source.data_dir.join(DATABASE_FILE)).await;
    if !has_database.unwrap_or(false) {
        return Err(BackupError::NotADataDir(source.data_dir.to_owned()));
    }
    ensure_outside(source.data_dir, parent)?;
    fs::create_dir_all(parent).await.map_err(make())?;
    remove_partials(parent).await?;
    let name = name_of(at);
    let dir = parent.join(&name);
    if fs::try_exists(&dir).await.map_err(make())? {
        return Err(BackupError::Exists(name));
    }
    let partial = parent.join(partial_of(&name));
    for _ in 0..ATTEMPTS {
        fs::create_dir(&partial).await.map_err(make())?;
        let built = build(source, &partial, at).await;
        if let Ok(Some((blobs, done))) = built {
            let Packed { packed, unpacked } = done;
            fs::rename(&partial, &dir).await.map_err(make())?;
            // The rename is durable once the directory that holds it is.
            let synced = fs::File::open(parent).await.map_err(make())?;
            synced.sync_all().await.map_err(make())?;
            let left_out = unpacked.len();
            tracing::info!(snapshot = %name, blobs, packed, left_out, "snapshot written");
            return Ok(Snapshot {
                dir,
                blobs,
                packed,
                unpacked,
            });
        }
        fs::remove_dir_all(&partial).await.map_err(make())?;
        built?;
    }
    Err(BackupError::Changing)
}
