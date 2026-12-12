use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId, Query};
use fgbudget_handlers::AppState;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    ASSISTANT, ASSISTANT_CONVERSATION, ASSISTANT_CONVERSATIONS, ASSISTANT_CONVERSATIONS_PAGE,
    ASSISTANT_TURNS,
};
use fgbudget_wire::{
    AssistantAskData, AssistantData, ConversationData, ConversationDetailData, ScopedPageQuery,
};
use fgbudget_wire_meta::{ApiError, CursorPage, ResponseData};

use crate::{about, list, stream};

type Reply<T> = Result<Json<ResponseData<T>>, ApiError>;

/// The assistant's routes. A turn is `ask`: a read-only key may converse, and its turns
/// are offered no tool that proposes. A turn waits on the model, so it has the long timeout.
pub fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(ASSISTANT, get_about)
        .read(ASSISTANT_CONVERSATIONS_PAGE, page)
        .ask(ASSISTANT_CONVERSATIONS, start)
        .long()
        .read(ASSISTANT_CONVERSATION, get)
        .delete(ASSISTANT_CONVERSATION, delete)
        .ask(ASSISTANT_TURNS, take_turn)
        .long()
        .done()
}

/// GET /assistant
async fn get_about(State(state): State<AppState>, actor: Actor) -> Reply<AssistantData> {
    Ok(Json(about::handle(&state, &actor)))
}

/// GET /assistant/conversations/page?size=&after=
async fn page(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Query(query): Query<ScopedPageQuery>,
) -> Reply<CursorPage<ConversationData>> {
    Ok(Json(list::page(&state, &actor, &scope, query).await?))
}

/// POST /assistant/conversations: the first message of a new conversation.
async fn start(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    headers: HeaderMap,
    Body(data): Body<AssistantAskData>,
) -> Result<Response, ApiError> {
    stream::respond(state, actor, scope, None, data, headers).await
}

/// GET /assistant/conversations/{id}
async fn get(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<ConversationDetailData> {
    Ok(Json(list::get(&state, &actor, &scope, &id).await?))
}

/// DELETE /assistant/conversations/{id}
async fn delete(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Reply<()> {
    Ok(Json(list::delete(&state, &actor, &scope, &id).await?))
}

/// POST /assistant/conversations/{id}/turns
async fn take_turn(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
    headers: HeaderMap,
    Body(data): Body<AssistantAskData>,
) -> Result<Response, ApiError> {
    stream::respond(state, actor, scope, Some(id), data, headers).await
}
