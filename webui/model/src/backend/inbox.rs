use async_trait::async_trait;

use super::Outcome;
use crate::{
    Accepted, Inbox, InboxBulkDone, InboxBulkInput, InboxCounts, InboxRescanDone, Resolution,
};

#[async_trait(?Send)]
pub trait InboxApi {
    async fn rescan_inbox(&self, ids: Vec<String>) -> Outcome<InboxRescanDone>;
    async fn inbox(&self) -> Outcome<Inbox>;
    async fn inbox_counts(&self) -> Outcome<InboxCounts>;
    /// Answers the counts after it, so the navigation's badge needs no other request.
    async fn resolve_inbox(&self, id: &str, resolution: Resolution) -> Outcome<InboxCounts>;
    async fn accept_suggestions(&self, ids: Vec<String>) -> Outcome<Accepted>;
    /// One answer to many items, the budget changed in one write.
    async fn bulk_inbox(&self, input: InboxBulkInput) -> Outcome<InboxBulkDone>;
}
