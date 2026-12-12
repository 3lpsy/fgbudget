use axum::{Json, extract::State};
use fgbudget_extractors::{Actor, EntityId};
use fgbudget_handlers::AppState;
use fgbudget_handlers::mcp_grants;
use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::{
    McpGrantData, McpPolicyData,
    api::{MCP_GRANT, MCP_GRANTS, MCP_POLICY},
};
use fgbudget_wire_meta::{ApiError, ResponseData};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(MCP_POLICY, policy)
        .read(MCP_GRANTS, list)
        .delete(MCP_GRANT, remove)
        .done()
}

async fn policy(State(state): State<AppState>, actor: Actor) -> Json<ResponseData<McpPolicyData>> {
    Json(mcp_grants::policy(&state, &actor))
}

async fn list(
    State(state): State<AppState>,
    actor: Actor,
) -> Result<Json<ResponseData<Vec<McpGrantData>>>, ApiError> {
    Ok(Json(mcp_grants::list(&state.db, &actor).await?))
}
async fn remove(
    State(state): State<AppState>,
    actor: Actor,
    EntityId(id): EntityId,
) -> Result<Json<ResponseData<()>>, ApiError> {
    Ok(Json(mcp_grants::revoke(&state.db, &actor, &id).await?))
}
