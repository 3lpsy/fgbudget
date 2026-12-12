use async_trait::async_trait;

use super::Outcome;
use crate::{Listing, Notice, NoticeCount};

#[async_trait(?Send)]
pub trait NoticeApi {
    /// The newest notices the person may see, `limit` at most.
    async fn notices(&self, unread_only: bool, limit: u32) -> Outcome<Listing<Notice>>;
    async fn unread_notices(&self) -> Outcome<NoticeCount>;
    async fn mark_notice_read(&self, id: i64) -> Outcome;
    async fn dismiss_notice(&self, id: i64) -> Outcome;
}
