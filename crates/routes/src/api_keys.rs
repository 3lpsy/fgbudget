use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::CACHE_CONTROL;
use fgbudget_extractors::{Actor, ApiKeyId, Body, Query};
use fgbudget_handlers::AppState;
use fgbudget_handlers::api_keys;
use fgbudget_wire::api::{API_KEY, API_KEYS, API_KEYS_PAGE};
use fgbudget_wire::{ApiKeyCreatedData, ApiKeyData, ApiKeyPageQuery, ApiKeyStoreData};
use fgbudget_wire_meta::{ApiError, CursorPage, Pagination, ResponseData};

use fgbudget_route_table::{Protocol, Route, Routes};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(API_KEYS, list)
        .read(API_KEYS_PAGE, page)
        .post(API_KEYS, post)
        .delete(API_KEY, delete)
        .done()
}

/// GET /api-keys?page=&size=
async fn list(
    State(state): State<AppState>,
    actor: Actor,
    Query(pagination): Query<Pagination>,
) -> Result<Json<ResponseData<Vec<ApiKeyData>>>, ApiError> {
    Ok(Json(
        api_keys::list::handle(&state.db, &actor, pagination).await?,
    ))
}

/// GET /api-keys/page?size=&after=
async fn page(
    State(state): State<AppState>,
    actor: Actor,
    Query(query): Query<ApiKeyPageQuery>,
) -> Result<Json<ResponseData<CursorPage<ApiKeyData>>>, ApiError> {
    let answer = api_keys::page::handle(&state.db, &actor, &state.pages, query).await?;
    Ok(Json(answer))
}

type Created = (
    StatusCode,
    [(axum::http::HeaderName, &'static str); 1],
    Json<ResponseData<ApiKeyCreatedData>>,
);

/// POST /api-keys. The answer holds the key, so nothing between here and the client may keep it.
async fn post(
    State(state): State<AppState>,
    actor: Actor,
    Body(data): Body<ApiKeyStoreData>,
) -> Result<Created, ApiError> {
    let result = api_keys::post::handle(&state.db, &actor, data).await?;
    Ok((
        StatusCode::CREATED,
        [(CACHE_CONTROL, "no-store")],
        Json(result),
    ))
}

/// DELETE /api-keys/{api_key}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    ApiKeyId(id): ApiKeyId,
) -> Result<Json<ResponseData<()>>, ApiError> {
    Ok(Json(api_keys::delete::handle(&state.db, &actor, id).await?))
}
