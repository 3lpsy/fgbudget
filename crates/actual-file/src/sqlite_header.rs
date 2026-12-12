use crate::error::UnpackError;

/// The database header SQLite reads first: magic, page size, journal mode and more.
pub(crate) const HEADER_BYTES: usize = 100;
const MAGIC: &[u8; 16] = b"SQLite format 3\0";
/// Header bytes 18 and 19, the write and read versions: 1 is a rollback journal, 2 is WAL.
const ROLLBACK_JOURNAL: [u8; 2] = [1, 1];

/// Checks the 100-byte header of a database file before SQLite is asked to open it.
pub(crate) fn ensure_rollback_sqlite(db: &[u8]) -> Result<(), UnpackError> {
    if db.len() < HEADER_BYTES || &db[..16] != MAGIC {
        return Err(UnpackError::NotSqlite);
    }
    if db[18..20] != ROLLBACK_JOURNAL {
        return Err(UnpackError::WalJournal);
    }
    Ok(())
}
