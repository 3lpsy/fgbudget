use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, CategoryId, MonthSegment};
use fgbudget_handlers::AppState;
use fgbudget_handlers::months;
use fgbudget_wire::api::{MONTH, MONTH_CATEGORY, MONTH_HOLD, MONTH_MOVES, SAVINGS_GOAL};
use fgbudget_wire::{
    BudgetMonthData, HoldPutData, MonthCategoryUpdateData, MoveMoneyData, SavingsGoalPutData,
};

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(MONTH, get)
        .patch(MONTH_CATEGORY, patch_category)
        .post(MONTH_MOVES, post_move)
        .put(MONTH_HOLD, put_hold)
        .delete(MONTH_HOLD, delete_hold)
        .put(SAVINGS_GOAL, put_goal)
        .done()
}

/// GET /months/{month}
async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    MonthSegment(month): MonthSegment,
) -> Reply<BudgetMonthData> {
    let mut budget = scope.read().await?;
    let answer = months::get::handle(&state.db, &mut budget, month).await?;
    Ok(Json(answer))
}

/// PATCH /months/{month}/categories/{category_id}
async fn patch_category(
    scope: BudgetScope,
    MonthSegment(month): MonthSegment,
    CategoryId(category): CategoryId,
    Body(data): Body<MonthCategoryUpdateData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let answer = months::patch_category::handle(&mut budget, month, &category, data).await?;
    Ok(Json(answer))
}

/// POST /months/{month}/moves
async fn post_move(
    scope: BudgetScope,
    MonthSegment(month): MonthSegment,
    Body(data): Body<MoveMoneyData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        months::post_move::handle(&mut budget, month, data).await?,
    ))
}

/// PUT /savings-goal
async fn put_goal(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<SavingsGoalPutData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    let answer = months::put_goal::handle(&state.db, &mut budget, data).await?;
    Ok(Json(answer))
}

/// PUT /months/{month}/hold
async fn put_hold(
    scope: BudgetScope,
    MonthSegment(month): MonthSegment,
    Body(data): Body<HoldPutData>,
) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(
        months::put_hold::handle(&mut budget, month, data).await?,
    ))
}

/// DELETE /months/{month}/hold
async fn delete_hold(scope: BudgetScope, MonthSegment(month): MonthSegment) -> Reply<()> {
    let mut budget = scope.open().await?;
    Ok(Json(months::delete_hold::handle(&mut budget, month).await?))
}
