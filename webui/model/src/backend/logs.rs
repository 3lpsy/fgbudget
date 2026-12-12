use async_trait::async_trait;

use super::Outcome;
use crate::{Listing, LogEntry, LogFilter};

#[async_trait(?Send)]
pub trait LogApi {
    /// The server's log, newest first unless the filter says otherwise. Admins only: anyone
    /// else is refused.
    async fn logs(&self, filter: LogFilter, limit: u32) -> Outcome<Listing<LogEntry>>;
}
