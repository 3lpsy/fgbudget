use chrono::{DateTime, Utc};
use fgbudget_wire_meta::{ApiError, Cursor, PageLimits};

/// What a request for one page asks, checked against the server's page sizes.
pub struct Paging {
    /// The rows the page holds at most.
    pub size: u32,
    /// Where it starts: the `next` of the page before, or none for the first.
    pub after: Option<Cursor>,
}

impl Paging {
    pub fn of(
        limits: &PageLimits,
        size: Option<u32>,
        after: Option<&str>,
    ) -> Result<Self, ApiError> {
        Ok(Self {
            size: limits.size(size)?,
            after: Cursor::of(after)?,
        })
    }
}

/// A moment as a cursor's key carries it: exact to the nanosecond, as the database keeps it,
/// so the next page starts at the very row the last one ended on.
pub fn moment_key(at: DateTime<Utc>) -> String {
    at.timestamp_nanos_opt().unwrap_or_default().to_string()
}

/// The moment a cursor's key names.
pub fn key_moment(cursor: &Cursor) -> Result<DateTime<Utc>, ApiError> {
    Ok(DateTime::from_timestamp_nanos(cursor.key_number::<i64>()?))
}
