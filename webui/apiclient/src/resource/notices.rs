use async_trait::async_trait;
use fgbudget_webui_model::{Listing, Notice, NoticeApi, NoticeCount};

use crate::client::{HttpBackend, Outcome};
use crate::{Method, Transport};

/// The most one request may ask for.
const MAX_SIZE: u32 = 1000;

#[async_trait(?Send)]
impl<T: Transport> NoticeApi for HttpBackend<T> {
    /// One more than wanted is asked for: its presence says the feed goes on.
    async fn notices(&self, unread_only: bool, limit: u32) -> Outcome<Listing<Notice>> {
        let limit = limit.clamp(1, MAX_SIZE - 1);
        let path = self
            .plain("/notices")
            .with("size", (limit + 1).to_string())
            .with_some("unread", unread_only.then_some("true"));
        let found: Vec<Notice> = self.get(path).await?;
        Ok(Listing::first(&found, limit))
    }

    async fn unread_notices(&self) -> Outcome<NoticeCount> {
        self.get(self.plain("/notices/unread-count")).await
    }

    async fn mark_notice_read(&self, id: i64) -> Outcome {
        let path = self.plain(&format!("/notices/{id}/read"));
        self.bare(Method::Post, path).await
    }

    async fn dismiss_notice(&self, id: i64) -> Outcome {
        let path = self.plain(&format!("/notices/{id}/dismiss"));
        self.bare(Method::Post, path).await
    }
}
