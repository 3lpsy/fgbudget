use std::path::Path;

use fgbudget_actual_file::{DB_FILE, Metadata, OpenMode, create, open, pack_dir};
use fgbudget_orm::file;
use fgbudget_queries::{NewFile, insert_file, new_uuid};
use sea_orm::DatabaseConnection;
use tempfile::TempDir;

use crate::{Lease, RegistryError};

/// The sync format every current client declares when it uploads.
const SYNC_VERSION: i16 = 2;

/// The local budget id in `metadata.json`, as a client names a new budget: the name with
/// everything outside `[A-Za-z0-9]` as `-`, then `-` and seven characters of the file id.
fn local_id(name: &str, file_id: &str) -> String {
    let safe = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let name: String = name.chars().map(safe).collect();
    let suffix: String = file_id.chars().filter(|c| *c != '-').take(7).collect();
    format!("{name}-{suffix}")
}

/// A new, empty budget file as a client builds one, in a temporary directory inside the data
/// directory: the one place the server is sure to be able to write. Gone when dropped.
pub struct FreshBudget {
    dir: TempDir,
}

impl FreshBudget {
    pub async fn build(data_dir: &Path, file_id: &str, name: &str) -> Result<Self, RegistryError> {
        let dir = tempfile::Builder::new()
            .prefix("fresh-")
            .tempdir_in(data_dir)?;
        let metadata = Metadata::new(local_id(name, file_id), name);
        create(dir.path(), &metadata).await?.close().await?;
        Ok(Self { dir })
    }

    /// The budget's database, to read what a new budget starts with. Close it before `zip`.
    pub async fn open(&self) -> Result<DatabaseConnection, RegistryError> {
        Ok(open(&self.dir.path().join(DB_FILE), OpenMode::ReadOnly).await?)
    }

    /// The zip a client would upload for it.
    pub async fn zip(&self) -> Result<Vec<u8>, RegistryError> {
        Ok(pack_dir(self.dir.path()).await?)
    }
}

impl Lease<'_> {
    /// Stores a new budget exactly as `upload-user-file` stores a client's first upload: the
    /// zip is validated, kept as the file's blob, given a row and a new sync group, and made
    /// the base of the live copy. Nothing tells it apart from a budget a client uploaded.
    pub async fn store_new(
        &mut self,
        fresh: &FreshBudget,
        name: &str,
        owner_id: &str,
        now: u64,
    ) -> Result<file::Model, RegistryError> {
        let zip = fresh.zip().await?;
        let staged = self.stage(&zip).await?;
        self.store_blob(&zip).await?;
        let new = NewFile {
            id: self.id.as_str().to_owned(),
            group_id: new_uuid()?,
            sync_version: Some(SYNC_VERSION),
            name: name.to_owned(),
            owner_id: owner_id.to_owned(),
        };
        let file = insert_file(&self.registry.db, new).await?;
        let group_id = file.group_id.clone().unwrap_or_default();
        self.install(staged, &group_id, now).await?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::local_id;

    #[test]
    fn the_local_id_is_safe_as_a_directory_name() {
        let id = local_id("Our home/2026", "0a1b2c3d-4e5f-4a6b-8c0d-1e2f3a4b5c01");
        assert_eq!(id, "Our-home-2026-0a1b2c3");
    }
}
