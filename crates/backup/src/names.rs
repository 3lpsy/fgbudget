use std::path::Path;

use chrono::{DateTime, NaiveDateTime, Utc};
use tokio::fs;

use crate::BackupError;

/// Where the worker keeps its snapshots, inside the data directory.
pub const BACKUPS_DIR: &str = "backups";
/// A snapshot's directory name: its UTC second, which also sorts by age.
const NAME_FORMAT: &str = "%Y%m%dT%H%M%SZ";
const PARTIAL_SUFFIX: &str = ".partial";

pub(crate) fn name_of(at: DateTime<Utc>) -> String {
    at.format(NAME_FORMAT).to_string()
}

/// The hidden name a snapshot is built under before it is renamed whole.
pub(crate) fn partial_of(name: &str) -> String {
    format!(".{name}{PARTIAL_SUFFIX}")
}

fn moment_of(name: &str) -> Option<DateTime<Utc>> {
    let moment = NaiveDateTime::parse_from_str(name, NAME_FORMAT).ok()?;
    // Only names this crate wrote: the same text back, nothing looser.
    (name_of(moment.and_utc()) == name).then(|| moment.and_utc())
}

/// The whole snapshots in a directory, oldest first. Anything else there is left alone.
async fn snapshots(parent: &Path) -> Result<Vec<(DateTime<Utc>, String)>, std::io::Error> {
    let mut entries = match fs::read_dir(parent).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let (Some(moment), true) = (moment_of(&name), entry.file_type().await?.is_dir()) {
            found.push((moment, name));
        }
    }
    found.sort();
    Ok(found)
}

/// When the newest whole snapshot in a directory was taken; none when there is none.
pub async fn newest(parent: &Path) -> Result<Option<DateTime<Utc>>, BackupError> {
    let found = snapshots(parent).await;
    let found = found.map_err(BackupError::io("could not list the snapshots"))?;
    Ok(found.last().map(|(moment, _)| *moment))
}

/// Removes all but the newest `keep` snapshots, and what interrupted runs left half built.
/// Returns how many whole snapshots went.
pub async fn prune(parent: &Path, keep: usize) -> Result<usize, BackupError> {
    let list = BackupError::io("could not list the snapshots");
    let found = snapshots(parent).await.map_err(list)?;
    let surplus = found.len().saturating_sub(keep);
    for (_, name) in found.iter().take(surplus) {
        let remove = BackupError::io("could not remove an old snapshot");
        fs::remove_dir_all(parent.join(name))
            .await
            .map_err(remove)?;
    }
    remove_partials(parent).await?;
    Ok(surplus)
}

/// Removes the half-built snapshots of interrupted runs: only names this crate gives one.
pub(crate) async fn remove_partials(parent: &Path) -> Result<(), BackupError> {
    let list = || BackupError::io("could not list the snapshots");
    let mut entries = match fs::read_dir(parent).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(list()(error)),
    };
    while let Some(entry) = entries.next_entry().await.map_err(list())? {
        let name = entry.file_name().to_string_lossy().into_owned();
        let inner = name
            .strip_prefix('.')
            .and_then(|name| name.strip_suffix(PARTIAL_SUFFIX));
        if inner.and_then(moment_of).is_some() {
            let remove = BackupError::io("could not remove a half-built snapshot");
            fs::remove_dir_all(entry.path()).await.map_err(remove)?;
        }
    }
    Ok(())
}
