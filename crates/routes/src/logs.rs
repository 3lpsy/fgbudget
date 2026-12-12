use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers::logs;
use fgbudget_wire::api::{LOGS, LOGS_PAGE};
use fgbudget_wire::{LogEntryData, LogPageQuery, LogQuery};
use fgbudget_wire_meta::CursorPage;

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(LOGS, list)
        .read(LOGS_PAGE, page)
        .done()
}

/// GET /logs?page=&size=&level=&target=&text=&request_id=&since=&until=&order=. Admins only.
async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(query): Query<LogQuery>,
) -> Reply<Vec<LogEntryData>> {
    Ok(Json(
        logs::list::handle(&state.observe, &actor, query).await?,
    ))
}

/// GET /logs/page?level=&target=&text=&request_id=&since=&until=&order=&size=&after=. Admins only.
async fn page(
    State(state): State<AppState>,
    actor: Actor,
    Query(query): Query<LogPageQuery>,
) -> Reply<CursorPage<LogEntryData>> {
    let (observe, pages) = (&state.observe, &state.pages);
    Ok(Json(
        logs::page::handle(observe, &actor, pages, query).await?,
    ))
}
