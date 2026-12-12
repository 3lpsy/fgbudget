use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::transactions::ignore;

use crate::reply::Reply;
use axum::{Json, extract::State};
use fgbudget_extractors::{BudgetScope, EntityId, Query};
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::{
    IgnoredTransactionData, ScopedPageQuery,
    api::{IGNORE_TRANSACTION, IGNORED_TRANSACTIONS, RESTORE_TRANSACTION},
};
use fgbudget_wire_meta::CursorPage;

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(IGNORED_TRANSACTIONS, list)
        .post(IGNORE_TRANSACTION, hide)
        .post(RESTORE_TRANSACTION, restore)
        .done()
}

async fn list(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<IgnoredTransactionData>> {
    let budget = scope.read().await?;
    Ok(Json(
        ignore::list(&state.db, &budget, &state.pages, query).await?,
    ))
}
async fn hide(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        ignore::ignore(&state.db, &mut scope.open().await?, &id).await?,
    ))
}
async fn restore(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        ignore::restore(&state.db, &mut scope.open().await?, &id).await?,
    ))
}
