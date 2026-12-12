use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::names;
use fgbudget_wire::ProposalDecisionData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::counts::pending;
use super::data::{ensure_enabled, ensure_may_decide, people, proposal_data};
use super::decide::{Approval, approve};
use super::get::stored;

const STALE: &str =
    "The budget changed since this was proposed. Look at what it would change now, then approve.";

/// Approves a proposal and makes its change, when the budget is still as the person saw
/// it and, given `shown`, the preview was not revised since. 409 otherwise: the proposal then
/// shows its new preview, or why it failed.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    shown: Option<i64>,
) -> Result<ResponseData<ProposalDecisionData>, ApiError> {
    ensure_enabled(state)?;
    ensure_may_decide(state, actor)?;
    match approve(state, actor, scope, id, shown).await? {
        Approval::Applied(_) => {}
        Approval::Stale => return Err(ApiError::conflict(STALE)),
        Approval::Failed(reason) => return Err(ApiError::conflict(reason)),
        Approval::NotPending => {
            return Err(ApiError::conflict(
                "This proposal was already decided or has expired",
            ));
        }
        Approval::NotFound => return Err(ApiError::not_found("Proposal not found")),
    }
    let file = scope.file();
    let proposal = stored(state, file, id).await?;
    let names = names(&state.db, people(&proposal)).await?;
    Ok(ResponseData::from_data(ProposalDecisionData {
        proposal: proposal_data(proposal, &names)?,
        pending: pending(state, file).await?,
    }))
}
