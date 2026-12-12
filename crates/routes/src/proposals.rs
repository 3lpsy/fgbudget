use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::{AppState, activity_log};
use fgbudget_handlers_proposals::proposals;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    ACTIVITY_PAGE, PROPOSAL, PROPOSAL_APPROVE, PROPOSAL_REJECT, PROPOSALS, PROPOSALS_BULK,
    PROPOSALS_COUNTS, PROPOSALS_PAGE,
};
use fgbudget_wire::{
    ActivityData, ActivityPageQuery, ProposalApproveQuery, ProposalBulkData,
    ProposalBulkResultData, ProposalCountsData, ProposalData, ProposalDecisionData,
    ProposalPageQuery, ProposalStoreData,
};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(PROPOSALS_PAGE, page)
        .read(PROPOSALS_COUNTS, counts)
        // Up to `bulk.max_items` approvals, each waiting its turn on the budget.
        .post(PROPOSALS_BULK, bulk)
        .long()
        .post(PROPOSALS, post)
        .read(PROPOSAL, get)
        .post(PROPOSAL_APPROVE, approve)
        .post(PROPOSAL_REJECT, reject)
        .read(ACTIVITY_PAGE, activity)
        .done()
}

/// GET /proposals/page?state=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ProposalPageQuery>,
) -> Reply<CursorPage<ProposalData>> {
    let answer = proposals::page::handle(&state, scope.file(), query).await?;
    Ok(Json(answer))
}

/// GET /proposals/counts
async fn counts(State(state): State<AppState>, scope: BudgetScope) -> Reply<ProposalCountsData> {
    let answer = proposals::counts::handle(&state, scope.file()).await?;
    Ok(Json(answer))
}

/// POST /proposals
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<ProposalStoreData>,
) -> Created<ProposalData> {
    created(proposals::post::handle(&state, &actor, &scope, data).await?)
}

/// GET /proposals/{id}
async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ProposalData> {
    let answer = proposals::get::handle(&state, scope.file(), &id).await?;
    Ok(Json(answer))
}

/// POST /proposals/{id}/approve?revised_at=
async fn approve(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<ProposalApproveQuery>,
) -> Reply<ProposalDecisionData> {
    let shown = query.revised_at;
    let answer = proposals::approve::handle(&state, &actor, &scope, &id, shown).await?;
    Ok(Json(answer))
}

/// POST /proposals/{id}/reject
async fn reject(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ProposalDecisionData> {
    let answer = proposals::reject::handle(&state, &actor, scope.file(), &id).await?;
    Ok(Json(answer))
}

/// POST /proposals/bulk
async fn bulk(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<ProposalBulkData>,
) -> Reply<ProposalBulkResultData> {
    let answer = proposals::bulk::handle(&state, &actor, &scope, data).await?;
    Ok(Json(answer))
}

/// GET /activity/page?action=&user=&size=&after=. Admins only.
async fn activity(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Query(query): Query<ActivityPageQuery>,
) -> Reply<CursorPage<ActivityData>> {
    let answer = activity_log::page::handle(&state, &actor, scope.file(), query).await?;
    Ok(Json(answer))
}
