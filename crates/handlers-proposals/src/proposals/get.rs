use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::{names, proposal_error};
use fgbudget_orm::file;
use fgbudget_proposals::Proposal;
use fgbudget_wire::ProposalData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, people, proposal_data};

/// A proposal of this budget, or 404: another budget's id names nothing here.
pub(crate) async fn stored(
    state: &AppState,
    file: &file::Model,
    id: &str,
) -> Result<Proposal, ApiError> {
    let found = state.proposals.find(&file.id, id).await;
    let found = found.map_err(proposal_error)?;
    found.ok_or_else(|| ApiError::not_found("Proposal not found"))
}

/// One proposal with its preview as it was last computed.
pub async fn handle(
    state: &AppState,
    file: &file::Model,
    id: &str,
) -> Result<ResponseData<ProposalData>, ApiError> {
    ensure_enabled(state)?;
    let proposal = stored(state, file, id).await?;
    let names = names(&state.db, people(&proposal)).await?;
    Ok(ResponseData::from_data(proposal_data(proposal, &names)?))
}
