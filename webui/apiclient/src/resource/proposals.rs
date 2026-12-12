use async_trait::async_trait;
use fgbudget_webui_model::{
    Page, PageRequest, Proposal, ProposalApi, ProposalBulkDone, ProposalBulkInput, ProposalCounts,
    ProposalDecision, ProposalInput, ProposalState,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

#[async_trait(?Send)]
impl<T: Transport> ProposalApi for HttpBackend<T> {
    async fn proposal_page(
        &self,
        state: Option<ProposalState>,
        page: PageRequest,
    ) -> Outcome<Page<Proposal>> {
        let path = self
            .scoped("/proposals/page")
            .with_some("state", state.map(ProposalState::as_str))
            .with_some("size", page.size.map(|size| size.to_string()))
            .with_some("after", page.after.as_deref());
        self.get(path).await
    }

    async fn proposal_counts(&self) -> Outcome<ProposalCounts> {
        self.get(self.scoped("/proposals/counts")).await
    }

    async fn proposal(&self, id: &str) -> Outcome<Proposal> {
        let path = format!("/proposals/{}", segment(id));
        self.get(self.scoped(&path)).await
    }

    async fn propose(&self, input: ProposalInput) -> Outcome<Proposal> {
        self.send(Method::Post, self.scoped("/proposals"), &input)
            .await
    }

    /// `revised_at=0` says the preview shown had never been revised.
    async fn approve_proposal(&self, id: &str, shown: Option<i64>) -> Outcome<ProposalDecision> {
        let path = format!("/proposals/{}/approve", segment(id));
        let path = self
            .scoped(&path)
            .with("revised_at", shown.unwrap_or(0).to_string());
        self.ask(Method::Post, path).await
    }

    async fn reject_proposal(&self, id: &str) -> Outcome<ProposalDecision> {
        let path = format!("/proposals/{}/reject", segment(id));
        self.ask(Method::Post, self.scoped(&path)).await
    }

    async fn decide_proposals(&self, input: ProposalBulkInput) -> Outcome<ProposalBulkDone> {
        self.send(Method::Post, self.scoped("/proposals/bulk"), &input)
            .await
    }
}
