use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_rules as rules;
use fgbudget_wire::api::{RULE, RULES, RULES_PAGE};
use fgbudget_wire::{RuleData, RuleStoreData, SearchPageQuery};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(RULES, list)
        .read(RULES_PAGE, page)
        .post(RULES, post)
        .put(RULE, put)
        .delete(RULE, delete)
        .done()
}

/// GET /rules
async fn list(State(state): State<AppState>, scope: BudgetScope) -> Reply<Vec<RuleData>> {
    let mut budget = scope.read().await?;
    Ok(Json(rules::list::handle(&state, &mut budget).await?))
}

/// GET /rules/page?search=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<SearchPageQuery>,
) -> Reply<CursorPage<RuleData>> {
    let mut budget = scope.read().await?;
    let answer = rules::page::handle(&state, &mut budget, &state.pages, query).await?;
    Ok(Json(answer))
}

/// POST /rules
async fn post(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<RuleStoreData>,
) -> Created<RuleData> {
    let mut budget = scope.open().await?;
    created(rules::post::handle(&state, &mut budget, data).await?)
}

/// PUT /rules/{id}
async fn put(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<RuleStoreData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        rules::put::handle(&state, &mut budget, &id, data).await?,
    ))
}

/// DELETE /rules/{id}
async fn delete(scope: BudgetScope, EntityId(id): EntityId) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(rules::delete::handle(&mut budget, &id).await?))
}
