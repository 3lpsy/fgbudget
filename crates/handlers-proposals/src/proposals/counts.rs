use chrono::Utc;
use fgbudget_orm::file;
use fgbudget_wire::ProposalCountsData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::proposal_error;

/// How many proposals wait in a budget; none while the feature is off.
pub(crate) async fn pending(state: &AppState, file: &file::Model) -> Result<u32, ApiError> {
    if !state.proposals.settings().enabled {
        return Ok(0);
    }
    let waiting = state.proposals.pending(&file.id, Utc::now()).await;
    waiting.map_err(proposal_error)
}

/// The count alone, for the inbox's chip and the navigation's badge.
pub async fn handle(
    state: &AppState,
    file: &file::Model,
) -> Result<ResponseData<ProposalCountsData>, ApiError> {
    Ok(ResponseData::from_data(ProposalCountsData {
        enabled: state.proposals.settings().enabled,
        pending: pending(state, file).await?,
    }))
}
