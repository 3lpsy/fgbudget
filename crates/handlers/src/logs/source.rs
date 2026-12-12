use fgbudget_log_store::LogStore;
use fgbudget_logging::{LogBuffer, LogEntry, LogOrder, LogQuery};
use fgbudget_wire_meta::ApiError;

use crate::Observe;

/// Where the log is read from: the file that outlives a restart when it is kept, the
/// process's buffer when it is not.
pub(crate) enum Source<'a> {
    Stored(&'a LogStore),
    Buffered(&'a LogBuffer),
}

impl<'a> Source<'a> {
    pub fn of(observe: &'a Observe) -> Self {
        match observe.log_store.as_deref() {
            Some(store) => Self::Stored(store),
            None => Self::Buffered(&observe.logs),
        }
    }

    /// The matching records after `cursor` in `order`, one past `limit`.
    pub async fn page(
        &self,
        query: &LogQuery,
        order: LogOrder,
        cursor: Option<u64>,
        limit: u32,
    ) -> Result<Vec<LogEntry>, ApiError> {
        match self {
            Self::Stored(store) => {
                let read = store.page(query, order, cursor, limit).await;
                read.map_err(store_error)
            }
            Self::Buffered(buffer) => {
                let limit = usize::try_from(limit).unwrap_or(usize::MAX);
                Ok(buffer.page_in(query, order, cursor, limit))
            }
        }
    }

    /// One numbered page of the matching records in `order`, and how many match in all.
    pub async fn search(
        &self,
        query: &LogQuery,
        order: LogOrder,
        page: u32,
        size: u32,
    ) -> Result<(Vec<LogEntry>, u64), ApiError> {
        match self {
            Self::Stored(store) => {
                let read = store.search(query, order, page, size).await;
                read.map_err(store_error)
            }
            Self::Buffered(buffer) => {
                let (entries, total) = buffer.search_in(query, order, page as usize, size as usize);
                Ok((entries, total as u64))
            }
        }
    }
}

fn store_error(error: fgbudget_log_store::StoreError) -> ApiError {
    tracing::error!(%error, "the log store could not be read");
    ApiError::panic("Internal server error")
}
