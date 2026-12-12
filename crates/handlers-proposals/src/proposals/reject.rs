use fgbudget_auth::Actor;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::names;
use fgbudget_orm::file;
use fgbudget_wire::ProposalDecisionData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::counts::pending;
use super::data::{ensure_enabled, ensure_may_decide, people, proposal_data};
use super::decide::reject;
use super::get::stored;

/// Rejects a pending proposal. The budget was never touched, so nothing is taken back.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    file: &file::Model,
    id: &str,
) -> Result<ResponseData<ProposalDecisionData>, ApiError> {
    ensure_enabled(state)?;
    ensure_may_decide(state, actor)?;
    let proposal = stored(state, file, id).await?;
    if !reject(state, actor, &proposal).await? {
        return Err(ApiError::conflict(
            "This proposal was already decided or has expired",
        ));
    }
    let proposal = stored(state, file, id).await?;
    let names = names(&state.db, people(&proposal)).await?;
    Ok(ResponseData::from_data(ProposalDecisionData {
        proposal: proposal_data(proposal, &names)?,
        pending: pending(state, file).await?,
    }))
}
