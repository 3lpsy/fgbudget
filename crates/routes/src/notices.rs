use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, NoticeId, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers::notices;
use fgbudget_wire::api::{NOTICE_DISMISS, NOTICE_READ, NOTICES, NOTICES_PAGE, NOTICES_UNREAD};
use fgbudget_wire::{NoticeCountData, NoticeData, NoticePageQuery, NoticeQuery};
use fgbudget_wire_meta::CursorPage;

use crate::reply::Reply;
use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(NOTICES, list)
        .read(NOTICES_PAGE, page)
        .read(NOTICES_UNREAD, unread)
        .post(NOTICE_READ, read)
        .post(NOTICE_DISMISS, dismiss)
        .done()
}

/// GET /notices?page=&size=&severity=&source=&unread=
async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(query): Query<NoticeQuery>,
) -> Reply<Vec<NoticeData>> {
    Ok(Json(notices::list::handle(&state.db, &actor, query).await?))
}

/// GET /notices/page?severity=&source=&unread=&size=&after=
async fn page(
    State(state): State<AppState>,
    actor: Actor,
    Query(query): Query<NoticePageQuery>,
) -> Reply<CursorPage<NoticeData>> {
    let answer = notices::page::handle(&state.db, &actor, &state.pages, query).await?;
    Ok(Json(answer))
}

/// GET /notices/unread-count
async fn unread(State(state): State<AppState>, actor: Actor) -> Reply<NoticeCountData> {
    Ok(Json(notices::unread::handle(&state.db, &actor).await?))
}

/// POST /notices/{notice}/read
async fn read(State(state): State<AppState>, actor: Actor, NoticeId(id): NoticeId) -> Reply<()> {
    Ok(Json(notices::read::handle(&state.db, &actor, id).await?))
}

/// POST /notices/{notice}/dismiss
async fn dismiss(State(state): State<AppState>, actor: Actor, NoticeId(id): NoticeId) -> Reply<()> {
    Ok(Json(notices::dismiss::handle(&state.db, &actor, id).await?))
}
