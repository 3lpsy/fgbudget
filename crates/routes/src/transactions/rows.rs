use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::transactions;
use fgbudget_wire::{
    TransactionBulkData, TransactionBulkResultData, TransactionData, TransactionDetailsData,
    TransactionDetailsStoreData, TransactionPageData, TransactionQuery, TransactionStoreData,
    TransactionSummaryData, TransactionSummaryQuery,
};

use crate::reply::{Created, Reply, created};

/// GET /transactions?account_id=&category_id=&category_group_id=&payee_id=&search=
/// &uncategorized=&uncleared=&from=&to=&size=&after=
pub(super) async fn list(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<TransactionQuery>,
) -> Reply<TransactionPageData> {
    let mut budget = scope.read().await?;
    let page = transactions::list::handle(&state.db, &mut budget, &state.pages, query).await?;
    Ok(Json(page))
}

/// GET /transactions/summary?account_id=&category_id=&category_group_id=&payee_id=&search=
/// &uncategorized=&uncleared=&from=&to=
pub(super) async fn summary(
    scope: BudgetScope,
    Query(query): Query<TransactionSummaryQuery>,
) -> Reply<TransactionSummaryData> {
    let mut budget = scope.read().await?;
    Ok(Json(
        transactions::summary::handle(&mut budget, query).await?,
    ))
}

/// POST /transactions
pub(super) async fn post(
    scope: BudgetScope,
    Body(data): Body<TransactionStoreData>,
) -> Created<TransactionData> {
    let mut budget = scope.open().await?;
    created(transactions::post::handle(&mut budget, data).await?)
}

/// POST /transactions/bulk
pub(super) async fn bulk(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<TransactionBulkData>,
) -> Reply<TransactionBulkResultData> {
    let mut budget = scope.open().await?;
    let done = transactions::bulk::handle(&state, &mut budget, data).await?;
    Ok(Json(done))
}

/// PUT /transactions/{id}
pub(super) async fn put(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<TransactionStoreData>,
) -> Reply<TransactionData> {
    let mut budget = scope.open().await?;
    let row = transactions::put::handle(&state, &mut budget, &id, data).await?;
    Ok(Json(row))
}

/// DELETE /transactions/{id}
pub(super) async fn delete(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let done = transactions::delete::handle(&state, &mut budget, &id).await?;
    Ok(Json(done))
}

pub(super) async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<TransactionData> {
    let mut budget = scope.read().await?;
    Ok(Json(
        transactions::list::get(&state.db, &mut budget, &id).await?,
    ))
}

/// GET /transactions/{id}/details
pub(super) async fn details(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<TransactionDetailsData> {
    Ok(Json(transactions::details::get(&state, &scope, &id).await?))
}

/// PUT /transactions/{id}/details
pub(super) async fn put_details(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<TransactionDetailsStoreData>,
) -> Reply<TransactionDetailsData> {
    Ok(Json(
        transactions::details::put(&state, &actor, &scope, &id, data).await?,
    ))
}
