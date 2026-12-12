use async_trait::async_trait;
use fgbudget_webui_model::{Listing, LogApi, LogEntry, LogFilter};

use crate::Transport;
use crate::client::{HttpBackend, Outcome};

/// The most one request may ask for.
const MAX_SIZE: u32 = 500;

/// A filter's text as the query carries it: nothing when it is blank.
fn typed(value: &str) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty()).then_some(value)
}

#[async_trait(?Send)]
impl<T: Transport> LogApi for HttpBackend<T> {
    /// One more than wanted is asked for: its presence says the log goes on.
    async fn logs(&self, filter: LogFilter, limit: u32) -> Outcome<Listing<LogEntry>> {
        let limit = limit.clamp(1, MAX_SIZE - 1);
        let path = self
            .plain("/logs")
            .with("size", (limit + 1).to_string())
            .with_some("level", filter.level.map(|level| level.as_str()))
            .with_some("text", typed(&filter.text))
            .with_some("request_id", typed(&filter.request_id))
            .with_some("since", filter.since_ms.map(|at| at.to_string()))
            .with_some("until", filter.until_ms.map(|at| at.to_string()))
            .with_some("order", filter.oldest_first.then_some("oldest"));
        let found: Vec<LogEntry> = self.get(path).await?;
        Ok(Listing::first(&found, limit))
    }
}
