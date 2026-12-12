use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, MonthSegment, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_recurring as recurring;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    RECURRING_BREAKDOWN, RECURRING_COMMITMENTS, RECURRING_ITEM, RECURRING_ITEM_CHARGES_PAGE,
    RECURRING_ITEMS, RECURRING_ITEMS_PAGE, RECURRING_SCAN, RECURRING_SUGGESTIONS_DECIDE,
    RECURRING_SUGGESTIONS_PAGE, RECURRING_SUGGESTIONS_UNDO, RECURRING_SUMMARY, RECURRING_UPCOMING,
};
use fgbudget_wire::{
    RecurringBreakdownData, RecurringChargeData, RecurringCommitmentsData, RecurringDecideData,
    RecurringDecideResultData, RecurringItemData, RecurringItemDetailData, RecurringItemStoreData,
    RecurringItemUpdateData, RecurringPageQuery, RecurringScanData, RecurringSuggestionData,
    RecurringSummaryData, RecurringUndoData, RecurringUpcomingData, RecurringUpcomingQuery,
    ScopedPageQuery,
};
use fgbudget_wire_meta::CursorPage;

use crate::reply::{Created, Reply, created};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(RECURRING_SUMMARY, summary)
        .read(RECURRING_BREAKDOWN, breakdown)
        .read(RECURRING_ITEMS_PAGE, page)
        .post(RECURRING_ITEMS, post)
        .read(RECURRING_ITEM, get)
        .patch(RECURRING_ITEM, patch)
        .delete(RECURRING_ITEM, delete)
        .read(RECURRING_ITEM_CHARGES_PAGE, charges)
        .read(RECURRING_UPCOMING, upcoming)
        .read(RECURRING_COMMITMENTS, commitments)
        .read(RECURRING_SUGGESTIONS_PAGE, suggestions)
        .post(RECURRING_SUGGESTIONS_DECIDE, decide)
        .post(RECURRING_SUGGESTIONS_UNDO, undo)
        .post(RECURRING_SCAN, scan)
        .done()
}

async fn breakdown(
    State(state): State<AppState>,
    scope: BudgetScope,
) -> Reply<RecurringBreakdownData> {
    Ok(Json(recurring::breakdown::handle(&state, &scope).await?))
}

/// GET /recurring/summary
async fn summary(State(state): State<AppState>, scope: BudgetScope) -> Reply<RecurringSummaryData> {
    Ok(Json(recurring::summary::handle(&state, &scope).await?))
}

/// GET /recurring/items/page?status=&search=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<RecurringPageQuery>,
) -> Reply<CursorPage<RecurringItemData>> {
    Ok(Json(recurring::page::handle(&state, &scope, query).await?))
}

/// POST /recurring/items
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<RecurringItemStoreData>,
) -> Created<RecurringItemDetailData> {
    created(recurring::post::handle(&state, &actor, &scope, data).await?)
}

/// GET /recurring/items/{id}
async fn get(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<RecurringItemDetailData> {
    Ok(Json(recurring::get::handle(&state, &scope, &id).await?))
}

/// PATCH /recurring/items/{id}
async fn patch(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<RecurringItemUpdateData>,
) -> Reply<RecurringItemDetailData> {
    let answer = recurring::patch::handle(&state, &actor, &scope, &id, data).await?;
    Ok(Json(answer))
}

/// DELETE /recurring/items/{id}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(
        recurring::delete::handle(&state, &actor, &scope, &id).await?,
    ))
}

/// GET /recurring/items/{id}/charges/page?size=&after=
async fn charges(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<RecurringChargeData>> {
    let answer = recurring::charges::handle(&state, &scope, &id, query).await?;
    Ok(Json(answer))
}

/// GET /recurring/upcoming?days=
async fn upcoming(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<RecurringUpcomingQuery>,
) -> Reply<RecurringUpcomingData> {
    Ok(Json(
        recurring::upcoming::handle(&state, &scope, query).await?,
    ))
}

/// GET /recurring/commitments/{month}
async fn commitments(
    State(state): State<AppState>,
    scope: BudgetScope,
    MonthSegment(month): MonthSegment,
) -> Reply<RecurringCommitmentsData> {
    let answer = recurring::commitments::handle(&state, &scope, month).await?;
    Ok(Json(answer))
}

/// GET /recurring/suggestions/page?size=&after=
async fn suggestions(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<RecurringSuggestionData>> {
    let answer = recurring::suggestions::handle(&state, &scope, query).await?;
    Ok(Json(answer))
}

/// POST /recurring/suggestions/decide
async fn decide(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<RecurringDecideData>,
) -> Reply<RecurringDecideResultData> {
    let answer = recurring::decide::handle(&state, &actor, &scope, data).await?;
    Ok(Json(answer))
}

/// POST /recurring/suggestions/undo
async fn undo(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<RecurringUndoData>,
) -> Reply<RecurringDecideResultData> {
    let answer = recurring::undo::handle(&state, &actor, &scope, data).await?;
    Ok(Json(answer))
}

/// POST /recurring/scan
async fn scan(State(state): State<AppState>, scope: BudgetScope) -> Reply<RecurringScanData> {
    Ok(Json(recurring::scan::handle(&state, &scope).await?))
}
