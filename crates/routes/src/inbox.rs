use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::inbox;
use fgbudget_wire::api::{
    INBOX, INBOX_ACCEPT, INBOX_BULK, INBOX_COUNTS, INBOX_PAGE, INBOX_RESCAN, INBOX_RESOLUTION,
};
use fgbudget_wire::{
    AcceptData, AcceptedData, InboxBulkData, InboxBulkResultData, InboxCountsData, InboxData,
    InboxItemData, InboxPageQuery, InboxRescanData, InboxRescanResultData, ResolutionData,
};

use fgbudget_wire_meta::CursorPage;

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(INBOX, get)
        .read(INBOX_PAGE, page)
        .read(INBOX_COUNTS, counts)
        .post(INBOX_ACCEPT, accept)
        .post(INBOX_BULK, bulk)
        .post(INBOX_RESCAN, rescan)
        .post(INBOX_RESOLUTION, resolve)
        .done()
}

/// GET /inbox
async fn get(State(state): State<AppState>, scope: BudgetScope) -> Reply<InboxData> {
    Ok(Json(
        inbox::get::handle(state.bridge.as_ref(), &scope).await?,
    ))
}

/// GET /inbox/page?kind=&size=&after=
async fn page(
    State(state): State<AppState>,
    scope: BudgetScope,
    Query(query): Query<InboxPageQuery>,
) -> Reply<CursorPage<InboxItemData>> {
    let bridge = state.bridge.as_ref();
    let answer = inbox::page::handle(bridge, &scope, &state.pages, query).await?;
    Ok(Json(answer))
}

/// GET /inbox/counts
async fn counts(State(state): State<AppState>, scope: BudgetScope) -> Reply<InboxCountsData> {
    let answer = inbox::counts::handle(state.bridge.as_ref(), scope.file()).await?;
    Ok(Json(answer))
}

/// POST /inbox/accept
async fn accept(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<AcceptData>,
) -> Reply<AcceptedData> {
    let answer = inbox::accept::handle(state.bridge.as_ref(), scope.file(), data).await?;
    Ok(Json(answer))
}

/// POST /inbox/bulk
async fn bulk(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<InboxBulkData>,
) -> Reply<InboxBulkResultData> {
    let (bridge, cap) = (state.bridge.as_ref(), state.bulk_max_items);
    let answer = inbox::bulk::handle(bridge, scope.file(), cap, data).await?;
    Ok(Json(answer))
}

/// POST /inbox/{id}/resolution
async fn resolve(
    State(state): State<AppState>,
    scope: BudgetScope,
    EntityId(id): EntityId,
    Body(data): Body<ResolutionData>,
) -> Reply<InboxCountsData> {
    let bridge = state.bridge.as_ref();
    let answer = inbox::resolve::handle(bridge, scope.file(), &id, data).await?;
    Ok(Json(answer))
}

async fn rescan(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<InboxRescanData>,
) -> Result<
    Json<fgbudget_wire_meta::ResponseData<InboxRescanResultData>>,
    fgbudget_handlers_transactions::transactions::suggest::SuggestRefusal,
> {
    Ok(Json(
        inbox::rescan::handle(
            state.bridge.as_ref(),
            scope.file(),
            state.bulk_max_items,
            data,
        )
        .await?,
    ))
}
