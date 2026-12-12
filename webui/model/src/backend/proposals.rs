use async_trait::async_trait;

use super::Outcome;
use crate::{
    Page, PageRequest, Proposal, ProposalBulkDone, ProposalBulkInput, ProposalCounts,
    ProposalDecision, ProposalInput, ProposalState,
};

/// Changes that wait for a person's approval. On a server with proposals off the reads
/// answer empty and the writes are refused as a switched-off feature.
#[async_trait(?Send)]
pub trait ProposalApi {
    /// Newest first, in one state when `state` is given.
    async fn proposal_page(
        &self,
        state: Option<ProposalState>,
        page: PageRequest,
    ) -> Outcome<Page<Proposal>>;
    async fn proposal_counts(&self) -> Outcome<ProposalCounts>;
    async fn proposal(&self, id: &str) -> Outcome<Proposal>;
    /// Stores a change for a person to approve. The budget is not touched.
    async fn propose(&self, input: ProposalInput) -> Outcome<Proposal>;
    /// Makes the change. `shown` is the `revised_at` of the preview the person saw, so one
    /// revised since is refused. A conflict means the budget moved, the preview was revised,
    /// the proposal failed or it was already decided: reading it again says which, and shows
    /// what it would change now.
    async fn approve_proposal(&self, id: &str, shown: Option<i64>) -> Outcome<ProposalDecision>;
    async fn reject_proposal(&self, id: &str) -> Outcome<ProposalDecision>;
    /// One decision for many, each on its own: what cannot be decided is skipped with a reason.
    async fn decide_proposals(&self, input: ProposalBulkInput) -> Outcome<ProposalBulkDone>;
}
