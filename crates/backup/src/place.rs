use std::path::{Component, Path, PathBuf};

use crate::BackupError;
use crate::names::BACKUPS_DIR;

/// A path with its links and dots resolved as far as it exists; the rest is appended as
/// written. A `..` in the part that does not exist yet is refused by the caller's check.
fn resolved(path: &Path) -> std::io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        match existing.canonicalize() {
            Ok(base) => {
                return Ok(rest.iter().rev().fold(base, |path, part| path.join(part)));
            }
            Err(error) => match (existing.parent(), existing.file_name()) {
                (Some(parent), Some(name)) => {
                    rest.push(name.to_owned());
                    existing = parent;
                }
                _ => return Err(error),
            },
        }
    }
}

/// Refuses a place for snapshots that is the data directory itself or anywhere inside it
/// except `backups/`, where the worker keeps its own.
pub(crate) fn ensure_outside(data_dir: &Path, parent: &Path) -> Result<(), BackupError> {
    let read = || BackupError::io("could not resolve the snapshot directory");
    let has_dots = parent.components().any(|part| part == Component::ParentDir);
    let data = data_dir.canonicalize().map_err(read())?;
    let place = resolved(parent).map_err(read())?;
    let is_inside = place.starts_with(&data) && !place.starts_with(data.join(BACKUPS_DIR));
    // Unresolved dots could climb back in after the check.
    let is_unresolved = has_dots && !parent.exists();
    if is_inside || is_unresolved {
        return Err(BackupError::InsideData);
    }
    Ok(())
}
