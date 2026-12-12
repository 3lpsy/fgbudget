use async_trait::async_trait;
use fgbudget_webui_model::{
    Accepted, Inbox, InboxApi, InboxBulkDone, InboxBulkInput, InboxCounts, InboxRescanDone,
    Resolution,
};
use serde::Serialize;

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[derive(Serialize)]
struct Accept {
    ids: Vec<String>,
}

#[async_trait(?Send)]
impl<T: Transport> InboxApi for HttpBackend<T> {
    async fn rescan_inbox(&self, ids: Vec<String>) -> Outcome<InboxRescanDone> {
        self.send(Method::Post, self.scoped("/inbox/rescan"), &Accept { ids })
            .await
    }
    async fn inbox(&self) -> Outcome<Inbox> {
        self.get(self.scoped("/inbox")).await
    }

    async fn inbox_counts(&self) -> Outcome<InboxCounts> {
        self.get(self.scoped("/inbox/counts")).await
    }

    async fn resolve_inbox(&self, id: &str, resolution: Resolution) -> Outcome<InboxCounts> {
        let path = format!("/inbox/{}/resolution", segment(id));
        self.send(Method::Post, self.scoped(&path), &resolution)
            .await
    }

    async fn accept_suggestions(&self, ids: Vec<String>) -> Outcome<Accepted> {
        self.send(Method::Post, self.scoped("/inbox/accept"), &Accept { ids })
            .await
    }

    async fn bulk_inbox(&self, input: InboxBulkInput) -> Outcome<InboxBulkDone> {
        self.send(Method::Post, self.scoped("/inbox/bulk"), &input)
            .await
    }
}
