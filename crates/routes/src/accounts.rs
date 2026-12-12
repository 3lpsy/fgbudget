use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, EntityId};
use fgbudget_handlers::AppState;
use fgbudget_handlers::accounts;
use fgbudget_wire::api::{
    ACCOUNT, ACCOUNT_CLOSE, ACCOUNT_RECONCILIATIONS, ACCOUNT_REOPEN, ACCOUNTS,
};
use fgbudget_wire::{
    AccountData, AccountStoreData, AccountUpdateData, CloseAccountData, ReconcileStoreData,
    ReconciliationData,
};

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(ACCOUNTS, list)
        .post(ACCOUNTS, post)
        .patch(ACCOUNT, patch)
        .post(ACCOUNT_CLOSE, close)
        .post(ACCOUNT_REOPEN, reopen)
        .post(ACCOUNT_RECONCILIATIONS, reconcile)
        .done()
}

/// GET /accounts
async fn list(State(state): State<AppState>, scope: BudgetScope) -> Reply<Vec<AccountData>> {
    let mut budget = scope.read().await?;
    let bank = state.bridge.as_ref().and_then(|worker| worker.bank());
    let answer = accounts::list::handle(&state.db, &mut budget, bank).await?;
    Ok(Json(answer))
}

/// POST /accounts
async fn post(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<AccountStoreData>,
) -> Created<AccountData> {
    let mut budget = scope.open().await?;
    created(accounts::post::handle(&state.db, &mut budget, data).await?)
}

/// POST /accounts/{id}/reconciliations
async fn reconcile(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<ReconcileStoreData>,
) -> Reply<ReconciliationData> {
    let mut budget = scope.open().await?;
    Ok(Json(
        accounts::reconcile::handle(&mut budget, &id, data).await?,
    ))
}

/// PATCH /accounts/{id}
async fn patch(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<AccountUpdateData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let answer = accounts::patch::handle(&state.db, &mut budget, &id, data).await?;
    Ok(Json(answer))
}

/// POST /accounts/{id}/close
async fn close(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<CloseAccountData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(accounts::close::handle(&mut budget, &id, data).await?))
}

/// POST /accounts/{id}/reopen
async fn reopen(scope: BudgetScope, EntityId(id): EntityId) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(accounts::reopen::handle(&mut budget, &id).await?))
}
