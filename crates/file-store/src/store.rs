use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tokio::fs;
use tokio::io::AsyncWriteExt;

use crate::FileId;

const BUDGETS_DIR: &str = "budgets";
const BLOB_FILE: &str = "blob.zip";
const BLOB_TEMP_FILE: &str = "blob.zip.tmp";
const LIVE_DIR: &str = "live";

/// A working directory beside a file's live copy. Each is emptied before it is handed out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    /// Where an upload is unpacked and rebuilt before it becomes the live copy.
    Staging,
    /// Where a download is packed.
    Scratch,
}

impl Area {
    fn dir(self) -> &'static str {
        match self {
            Self::Staging => "staging",
            Self::Scratch => "scratch",
        }
    }
}

/// The budget files under `<data_dir>/budgets`, one directory per file id. Nothing here locks:
/// one writer at a time works on a file, which `fgbudget-open-budgets` ensures.
#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
}

impl FileStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join(BUDGETS_DIR),
        }
    }

    fn dir(&self, id: &FileId) -> PathBuf {
        self.root.join(id.as_str())
    }

    /// The live copy's directory: `db.sqlite` and `metadata.json`.
    pub fn live_dir(&self, id: &FileId) -> PathBuf {
        self.dir(id).join(LIVE_DIR)
    }

    /// Stores the blob a client uploaded, replacing the last one. Written beside its place,
    /// synced and renamed, so a reader or a crash sees the old blob or the new one, whole.
    pub async fn write_blob(&self, id: &FileId, bytes: &[u8]) -> io::Result<()> {
        let dir = self.dir(id);
        fs::create_dir_all(&dir).await?;
        let temp = dir.join(BLOB_TEMP_FILE);
        let mut file = fs::File::create(&temp).await?;
        file.write_all(bytes).await?;
        file.sync_all().await?;
        drop(file);
        fs::rename(&temp, dir.join(BLOB_FILE)).await?;
        // The rename is durable once the directory is.
        fs::File::open(&dir).await?.sync_all().await
    }

    /// The stored blob, or `None` when the file has none.
    pub async fn read_blob(&self, id: &FileId) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.dir(id).join(BLOB_FILE)).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Where a working directory of the file is, whether or not it exists.
    pub fn area_dir(&self, id: &FileId, area: Area) -> PathBuf {
        self.dir(id).join(area.dir())
    }

    /// An empty working directory for the file; whatever an interrupted run left is removed.
    pub async fn fresh(&self, id: &FileId, area: Area) -> io::Result<PathBuf> {
        let dir = self.area_dir(id, area);
        remove_dir(&dir).await?;
        fs::create_dir_all(&dir).await?;
        Ok(dir)
    }

    /// Removes a working directory once its work is done, with every part inside it.
    pub async fn discard(&self, id: &FileId, area: Area) -> io::Result<()> {
        remove_dir(&self.area_dir(id, area)).await
    }

    /// An empty directory of its own inside the working directory, for one of several callers
    /// working on the file at once: `part` tells them apart.
    pub async fn fresh_part(&self, id: &FileId, area: Area, part: u64) -> io::Result<PathBuf> {
        let dir = self.part_dir(id, area, part);
        remove_dir(&dir).await?;
        fs::create_dir_all(&dir).await?;
        Ok(dir)
    }

    /// Removes one part once its work is done.
    pub async fn discard_part(&self, id: &FileId, area: Area, part: u64) -> io::Result<()> {
        remove_dir(&self.part_dir(id, area, part)).await
    }

    fn part_dir(&self, id: &FileId, area: Area, part: u64) -> PathBuf {
        self.area_dir(id, area).join(format!("part-{part}"))
    }

    /// Whether the file has a live copy on disk.
    pub async fn has_live(&self, id: &FileId, db_file: &str) -> io::Result<bool> {
        fs::try_exists(self.live_dir(id).join(db_file)).await
    }

    /// Removes the live copy. Close its database first.
    pub async fn remove_live(&self, id: &FileId) -> io::Result<()> {
        remove_dir(&self.live_dir(id)).await
    }

    /// Makes the staging directory the live copy, in one rename. Close both databases first.
    pub async fn promote_staging(&self, id: &FileId) -> io::Result<()> {
        let live = self.live_dir(id);
        remove_dir(&live).await?;
        fs::rename(self.area_dir(id, Area::Staging), live).await
    }
}

async fn remove_dir(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir).await {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
