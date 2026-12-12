use async_trait::async_trait;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::{ProposalFiling, Proposer};
use fgbudget_proposals::{Draft, Proposal};
use fgbudget_wire::ProposalActionData;
use fgbudget_wire_meta::ApiError;

use crate::proposals::post;

/// The proposals area's preview, which `AppState` carries for mail and reference jobs.
pub struct Filing;

#[async_trait]
impl ProposalFiling for Filing {
    async fn prepare(
        &self,
        state: &AppState,
        scope: &BudgetScope,
        action: &ProposalActionData,
        proposer: &Proposer,
        note: String,
    ) -> Result<(Draft, u32), ApiError> {
        post::prepare(state, scope, action, proposer, note).await
    }

    async fn file(
        &self,
        state: &AppState,
        scope: &BudgetScope,
        action: &ProposalActionData,
        proposer: Proposer,
        note: String,
    ) -> Result<Proposal, ApiError> {
        post::file(state, scope, action, proposer, note).await
    }
}
