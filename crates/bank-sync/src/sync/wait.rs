use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use fgbudget_queries::{bank_requests_wait, list_bank_account_links};

use super::fetch::range;
use crate::{BankSync, BankSyncError};

impl BankSync {
    /// When a sync of this connection would be let through by its day of requests, if not
    /// now. It reads only, so "sync now" can say when instead of starting a run that is refused.
    pub async fn sync_wait(
        &self,
        connection_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<DateTime<Utc>>, BankSyncError> {
        let links = list_bank_account_links(&self.db, &[connection_id.to_owned()]).await?;
        // A sync that sends nothing, or that fails before it sends, waits for nothing.
        // The catch-up of an account off balance stays inside one request, so it is not read.
        let none = (&HashSet::new(), &HashMap::new());
        let Some(range) = range(&links, none, &self.settings, at) else {
            return Ok(None);
        };
        let Ok(query) = self.sync_query(&links, range) else {
            return Ok(None);
        };
        let Ok(wanted) = self.client.request_count(&query) else {
            return Ok(None);
        };
        let limit = self.settings.max_daily_requests;
        Ok(bank_requests_wait(&self.db, connection_id, wanted, limit, at).await?)
    }
}
