use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use zip::ZipArchive;

use crate::error::{BudgetFileError, UnpackError};
use crate::layout::{DB_FILE, METADATA_FILE};
use crate::sqlite_header::{HEADER_BYTES, ensure_rollback_sqlite};

/// `metadata.json` holds a few keys; one this large is no client's.
const MAX_METADATA_BYTES: u64 = 64 * 1024;
/// What one read of the database entry inflates before it is written out.
const CHUNK_BYTES: usize = 64 * 1024;

/// Size bounds on an uploaded zip, in bytes. The defaults are the client's own on download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The zip as received.
    pub archive: u64,
    /// One entry, uncompressed.
    pub entry: u64,
    /// Both entries, uncompressed.
    pub total: u64,
}

impl Default for Limits {
    fn default() -> Self {
        const CLIENT_LIMIT: u64 = 500 * 1024 * 1024;
        Self {
            archive: CLIENT_LIMIT,
            entry: CLIENT_LIMIT,
            total: CLIENT_LIMIT,
        }
    }
}

/// A budget zip with exactly `db.sqlite` and `metadata.json` at the root, each declared
/// within the limits. Nothing is inflated until asked for.
pub(crate) struct Archive<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    limits: Limits,
    db: usize,
    metadata: usize,
}

impl<'a> Archive<'a> {
    pub(crate) fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, UnpackError> {
        if bytes.len() as u64 > limits.archive {
            return Err(UnpackError::TooLarge);
        }
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| UnpackError::NotZip)?;
        let (mut db, mut metadata) = (None, None);
        for index in 0..zip.len() {
            let entry = zip.by_index_raw(index).map_err(|_| UnpackError::NotZip)?;
            let slot = match entry.name_raw() {
                name if !is_safe_name(name) => return Err(UnpackError::UnsafeEntryName),
                name if name == DB_FILE.as_bytes() => &mut db,
                name if name == METADATA_FILE.as_bytes() => &mut metadata,
                _ => return Err(UnpackError::UnexpectedEntry),
            };
            // The declared size is the uploader's claim, so every read is bounded as well.
            if entry.size() > limits.entry {
                return Err(UnpackError::TooLarge);
            }
            *slot = Some(index);
        }
        Ok(Self {
            zip,
            limits: *limits,
            db: db.ok_or(UnpackError::MissingEntry(DB_FILE))?,
            metadata: metadata.ok_or(UnpackError::MissingEntry(METADATA_FILE))?,
        })
    }

    /// `metadata.json`, inflated.
    pub(crate) fn metadata(&mut self) -> Result<Vec<u8>, UnpackError> {
        let limit = self.limits.entry.min(MAX_METADATA_BYTES);
        let mut entry = self
            .zip
            .by_index(self.metadata)
            .map_err(|_| UnpackError::NotZip)?;
        let mut content = Vec::new();
        (&mut entry)
            .take(limit + 1)
            .read_to_end(&mut content)
            .map_err(|_| UnpackError::NotZip)?;
        if content.len() as u64 > limit {
            return Err(UnpackError::TooLarge);
        }
        Ok(content)
    }

    /// Inflates `db.sqlite` into a file at `path`, at most `room` bytes, once its header shows
    /// a rollback-journal SQLite database: an upload never sits inflated in memory, and one
    /// that is no database is refused before the rest is inflated. A refusal may leave part
    /// of the file for the caller to remove.
    pub(crate) fn inflate_db(&mut self, path: &Path, room: u64) -> Result<(), BudgetFileError> {
        let limit = self.limits.entry.min(room);
        let mut entry = self
            .zip
            .by_index(self.db)
            .map_err(|_| UnpackError::NotZip)?;
        let mut header = [0_u8; HEADER_BYTES];
        let mut filled = 0;
        while filled < HEADER_BYTES {
            match entry.read(&mut header[filled..]) {
                Ok(0) => break,
                Ok(read) => filled += read,
                Err(_) => return Err(UnpackError::NotZip.into()),
            }
        }
        ensure_rollback_sqlite(&header[..filled])?;
        let mut written = filled as u64;
        if written > limit {
            return Err(UnpackError::TooLarge.into());
        }
        let mut file = File::create(path)?;
        file.write_all(&header[..filled])?;
        let mut chunk = vec![0_u8; CHUNK_BYTES];
        loop {
            let read = entry.read(&mut chunk).map_err(|_| UnpackError::NotZip)?;
            if read == 0 {
                return Ok(());
            }
            written += read as u64;
            if written > limit {
                return Err(UnpackError::TooLarge.into());
            }
            file.write_all(&chunk[..read])?;
        }
    }
}

/// The client's rule for an entry name: no `..` segment, NUL, backslash, drive prefix or leading
/// slash. Checked on the raw bytes, before any decoding can hide one.
pub(crate) fn is_safe_name(name: &[u8]) -> bool {
    let has_drive = name.len() >= 2 && name[0].is_ascii_alphabetic() && name[1] == b':';
    !(name.is_empty()
        || name.starts_with(b"/")
        || has_drive
        || name.contains(&0)
        || name.contains(&b'\\')
        || name.split(|&byte| byte == b'/').any(|part| part == b".."))
}
