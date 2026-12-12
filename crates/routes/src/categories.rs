use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_categories as categories;
use fgbudget_wire::api::{
    CATEGORIES, CATEGORY, CATEGORY_GROUP, CATEGORY_GROUP_HISTORY, CATEGORY_GROUP_MOVE,
    CATEGORY_GROUPS, CATEGORY_HISTORY, CATEGORY_MOVE, CATEGORY_TOP_PAYEES, CATEGORY_USAGE,
};
use fgbudget_wire::{
    CategoryData, CategoryGroupData, CategoryMoveData, CategoryStoreData, CategoryUsageData,
    CategoryUsageQuery, GroupMoveData, GroupStoreData, MoveToQuery, NameHiddenUpdateData,
    PlanPointData, SpendingQuery, TopPayeeData, TopPayeesQuery,
};

use crate::reply::{Created, Reply, created};
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(CATEGORY_GROUPS, list_groups)
        .post(CATEGORY_GROUPS, post_group)
        .patch(CATEGORY_GROUP, patch_group)
        .delete(CATEGORY_GROUP, delete_group)
        .post(CATEGORY_GROUP_MOVE, post_group_move)
        .post(CATEGORIES, post)
        .patch(CATEGORY, patch)
        .delete(CATEGORY, delete)
        .post(CATEGORY_MOVE, post_move)
        .read(CATEGORY_USAGE, usage)
        .read(CATEGORY_HISTORY, history)
        .read(CATEGORY_TOP_PAYEES, top_payees)
        .read(CATEGORY_GROUP_HISTORY, group_history)
        .done()
}

/// GET /category-groups
async fn list_groups(scope: BudgetScope) -> Reply<Vec<CategoryGroupData>> {
    let mut budget = scope.read().await?;
    Ok(Json(categories::list_groups::handle(&mut budget).await?))
}

/// POST /category-groups
async fn post_group(
    scope: BudgetScope,
    Body(data): Body<GroupStoreData>,
) -> Created<CategoryGroupData> {
    let mut budget = scope.open().await?;
    created(categories::post_group::handle(&mut budget, data).await?)
}

/// PATCH /category-groups/{id}
async fn patch_group(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<NameHiddenUpdateData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        categories::patch_group::handle(&mut budget, &id, data).await?,
    ))
}

/// POST /categories
async fn post(scope: BudgetScope, Body(data): Body<CategoryStoreData>) -> Created<CategoryData> {
    let mut budget = scope.open().await?;
    created(categories::post::handle(&mut budget, data).await?)
}

/// PATCH /categories/{id}
async fn patch(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<NameHiddenUpdateData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        categories::patch::handle(&mut budget, &id, data).await?,
    ))
}

/// DELETE /categories/{id}
async fn delete(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<MoveToQuery>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let move_to = query.move_to.as_deref();
    Ok(Json(
        categories::delete::handle(&mut budget, &id, move_to).await?,
    ))
}

/// DELETE /category-groups/{id}
async fn delete_group(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<MoveToQuery>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let move_to = query.move_to.as_deref();
    Ok(Json(
        categories::delete_group::handle(&mut budget, &id, move_to).await?,
    ))
}

/// POST /categories/{id}/move
async fn post_move(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<CategoryMoveData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        categories::post_move::handle(&mut budget, &id, data).await?,
    ))
}

/// POST /category-groups/{id}/move
async fn post_group_move(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<GroupMoveData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        categories::post_group_move::handle(&mut budget, &id, data).await?,
    ))
}

/// GET /category-usage?month=YYYY-MM
async fn usage(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<CategoryUsageQuery>,
) -> Reply<CategoryUsageData> {
    let mut budget = scope.read().await?;
    let activity = &state.observe.activity;
    let answer = categories::usage::handle(&state.db, activity, &mut budget, query).await?;
    Ok(Json(answer))
}

/// GET /categories/{id}/history?from=YYYY-MM&to=YYYY-MM
async fn history(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<SpendingQuery>,
) -> Reply<Vec<PlanPointData>> {
    let mut budget = scope.read().await?;
    Ok(Json(
        categories::history::handle(&mut budget, &id, query).await?,
    ))
}

/// GET /category-groups/{id}/history?from=YYYY-MM&to=YYYY-MM
async fn group_history(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<SpendingQuery>,
) -> Reply<Vec<PlanPointData>> {
    let mut budget = scope.read().await?;
    Ok(Json(
        categories::group_history::handle(&mut budget, &id, query).await?,
    ))
}

/// GET /categories/{id}/top-payees?from=YYYY-MM-DD&to=YYYY-MM-DD
async fn top_payees(
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<TopPayeesQuery>,
) -> Reply<Vec<TopPayeeData>> {
    let mut budget = scope.read().await?;
    Ok(Json(
        categories::top_payees::handle(&mut budget, &id, query).await?,
    ))
}
