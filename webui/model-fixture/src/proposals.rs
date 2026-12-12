//! The proposal API of the pretend server.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::pages::cut;
use crate::state::Outcome;
use fgbudget_webui_model::{
    BackendError, Page, PageRequest, Proposal, ProposalApi, ProposalBulkDone, ProposalBulkInput,
    ProposalCounts, ProposalDecision, ProposalInput, ProposalState,
};

impl FixtureBackend {
    /// Whoever is signed in: the one a decision is recorded as.
    pub(super) fn viewer(&self) -> &'static str {
        if self.is_member { "Alex" } else { "Sam" }
    }
}

#[async_trait(?Send)]
impl ProposalApi for FixtureBackend {
    async fn proposal_page(
        &self,
        state: Option<ProposalState>,
        page: PageRequest,
    ) -> Outcome<Page<Proposal>> {
        let is_on = self.has_features;
        self.read(|book| {
            let all = book.proposals.iter().map(|row| row.proposal.clone());
            let shown = all.filter(|row| is_on && state.is_none_or(|state| row.state == state));
            cut(shown.collect(), &page, |row| row.id.clone())
        })
    }

    async fn proposal_counts(&self) -> Outcome<ProposalCounts> {
        let enabled = self.has_features;
        self.read(|book| {
            Ok(ProposalCounts {
                enabled,
                pending: if enabled { book.pending_proposals() } else { 0 },
            })
        })
    }

    async fn proposal(&self, id: &str) -> Outcome<Proposal> {
        self.read(|book| {
            self.ensure_feature()?;
            let found = book.proposals.iter().find(|row| row.proposal.id == id);
            Ok(found.ok_or(BackendError::NotFound)?.proposal.clone())
        })
    }

    async fn propose(&self, input: ProposalInput) -> Outcome<Proposal> {
        self.act(|book| book.propose(input, self.viewer()))
    }

    async fn approve_proposal(&self, id: &str, _shown: Option<i64>) -> Outcome<ProposalDecision> {
        self.act(|book| book.approve_proposal(id, self.viewer()))
    }

    async fn reject_proposal(&self, id: &str) -> Outcome<ProposalDecision> {
        self.act(|book| book.reject_proposal(id, self.viewer()))
    }

    async fn decide_proposals(&self, input: ProposalBulkInput) -> Outcome<ProposalBulkDone> {
        if input.ids.is_empty() {
            return Err(BackendError::invalid("Name 1 to 5000 proposals at a time"));
        }
        self.act(|book| Ok(book.decide_proposals(input, self.viewer())))
    }
}
