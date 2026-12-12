use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId};
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::merges;
use fgbudget_wire::{MergeCandidatesData, MergeStoreData, SplitApartData, TransactionData};

use crate::reply::Reply;

/// GET /transactions/{id}/merge-candidates
pub(super) async fn merge_candidates(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MergeCandidatesData> {
    let mut budget = scope.read().await?;
    let found =
        merges::candidates::handle(&state.db, &mut budget, &state.merge, &id, false).await?;
    Ok(Json(found))
}

pub(super) async fn transfer_candidates(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<MergeCandidatesData> {
    let mut budget = scope.read().await?;
    Ok(Json(
        merges::candidates::handle(&state.db, &mut budget, &state.merge, &id, true).await?,
    ))
}

pub(super) async fn confirm_transfer(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<fgbudget_wire::ConfirmTransferData>,
) -> Reply<TransactionData> {
    let mut budget = scope.open().await?;
    Ok(Json(
        merges::link_transfer::confirm(
            &state,
            &mut budget,
            (&actor.user_id, &state.merge),
            &id,
            data,
        )
        .await?,
    ))
}

/// POST /transactions/{id}/merge
pub(super) async fn merge(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MergeStoreData>,
) -> Reply<TransactionData> {
    let mut budget = scope.open().await?;
    let merged = merges::merge::handle(&state.db, &mut budget, &actor.user_id, &id, data).await?;
    Ok(Json(merged))
}

/// POST /transactions/{id}/split-apart
pub(super) async fn split_apart(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<SplitApartData> {
    let mut budget = scope.open().await?;
    let apart = merges::split_apart::handle(&state.db, &mut budget, &actor.user_id, &id).await?;
    Ok(Json(apart))
}

/// POST /transactions/{id}/link-transfer
pub(super) async fn link_transfer(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MergeStoreData>,
) -> Reply<TransactionData> {
    let mut budget = scope.open().await?;
    let by = (actor.user_id.as_str(), &state.merge);
    let linked = merges::link_transfer::handle(&state.db, &mut budget, by, &id, data).await?;
    Ok(Json(linked))
}
