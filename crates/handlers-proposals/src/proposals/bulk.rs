use std::collections::HashSet;

use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::proposal_error;
use fgbudget_wire::{
    ProposalBulkActionData, ProposalBulkData, ProposalBulkResultData, ProposalSkipData,
    ProposalSkipReason,
};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::counts::pending;
use super::data::{ensure_enabled, ensure_may_decide};
use super::decide::{Approval, approve, reject};

// One decision. None: it was made. `shown` is the revision the person saw, for an approval.
async fn decide(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    (id, action, shown): (&str, ProposalBulkActionData, Option<i64>),
    undo: &mut Vec<fgbudget_wire::ProposalUndoData>,
) -> Result<Option<ProposalSkipReason>, ApiError> {
    if action == ProposalBulkActionData::Approve {
        return Ok(match approve(state, actor, scope, id, shown).await? {
            Approval::Applied(taken_back) => {
                undo.extend(taken_back);
                None
            }
            Approval::Stale => Some(ProposalSkipReason::Stale),
            Approval::Failed(_) => Some(ProposalSkipReason::Failed),
            Approval::NotPending => Some(ProposalSkipReason::NotPending),
            Approval::NotFound => Some(ProposalSkipReason::NotFound),
        });
    }
    let found = state.proposals.find(&scope.file().id, id).await;
    let Some(proposal) = found.map_err(proposal_error)? else {
        return Ok(Some(ProposalSkipReason::NotFound));
    };
    let is_rejected = reject(state, actor, &proposal).await?;
    Ok((!is_rejected).then_some(ProposalSkipReason::NotPending))
}

/// Decides many proposals the same way, each on its own: one that is stale, failed or
/// already decided is skipped with its reason and the rest go on. More than `bulk.max_items`
/// is refused.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: ProposalBulkData,
) -> Result<ResponseData<ProposalBulkResultData>, ApiError> {
    ensure_enabled(state)?;
    ensure_may_decide(state, actor)?;
    let cap = state.bulk_max_items;
    if data.ids.len() > cap as usize {
        return Err(ApiError::invalid(format!(
            "A bulk action takes at most {cap} proposals"
        )));
    }
    let (mut applied, mut skipped, mut undo) = (0, Vec::new(), Vec::new());
    // An id named twice is one proposal.
    let mut seen = HashSet::new();
    for id in data.ids.iter().filter(|id| seen.insert(id.as_str())) {
        let revisions = data.revised_at.as_ref();
        let shown = revisions.map(|shown| shown.get(id.as_str()).copied().unwrap_or(0));
        let what = (id.as_str(), data.action, shown);
        match decide(state, actor, scope, what, &mut undo).await? {
            None => applied += 1,
            Some(reason) => skipped.push(ProposalSkipData {
                id: id.clone(),
                reason,
            }),
        }
    }
    tracing::info!(
        budget_id = %scope.file().id,
        applied,
        skipped = skipped.len(),
        "proposals decided in bulk"
    );
    Ok(ResponseData::from_data(ProposalBulkResultData {
        applied,
        skipped,
        undo,
        pending: pending(state, scope.file()).await?,
    }))
}
