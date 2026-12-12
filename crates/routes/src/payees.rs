use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_payees as payees;
use fgbudget_wire::api::{PAYEE, PAYEE_MERGE, PAYEES, PAYEES_PAGE};
use fgbudget_wire::{MergePayeesData, PayeeData, PayeeStoreData, SearchPageQuery};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(PAYEES, list)
        .read(PAYEES_PAGE, page)
        .post(PAYEES, post)
        .put(PAYEE, put)
        .delete(PAYEE, delete)
        .post(PAYEE_MERGE, merge)
        .done()
}

/// GET /payees
async fn list(scope: BudgetScope) -> Reply<Vec<PayeeData>> {
    let mut budget = scope.read().await?;
    Ok(Json(payees::list::handle(&mut budget).await?))
}

/// GET /payees/page?search=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<SearchPageQuery>,
) -> Reply<CursorPage<PayeeData>> {
    let mut budget = scope.read().await?;
    let answer = payees::page::handle(&mut budget, &state.pages, query).await?;
    Ok(Json(answer))
}

/// POST /payees
async fn post(scope: BudgetScope, Body(data): Body<PayeeStoreData>) -> Created<PayeeData> {
    let mut budget = scope.open().await?;
    created(payees::post::handle(&mut budget, data).await?)
}

/// PUT /payees/{id}
async fn put(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<PayeeStoreData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(payees::put::handle(&mut budget, &id, data).await?))
}

/// DELETE /payees/{id}
async fn delete(scope: BudgetScope, EntityId(id): EntityId) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(payees::delete::handle(&mut budget, &id).await?))
}

/// POST /payees/{id}/merge
async fn merge(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<MergePayeesData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(payees::merge::handle(&mut budget, &id, data).await?))
}
