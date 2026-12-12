use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_orm::DbConnection;
use fgbudget_wire::{McpGrantData, McpPolicyData};
use fgbudget_wire_meta::{ApiError, ResponseData};

pub fn policy(state: &crate::AppState, actor: &Actor) -> ResponseData<McpPolicyData> {
    let settings = &state.mcp.settings;
    let provider = state.sign_in.openid.as_ref();
    let has_consent = settings.consent.is_some() && state.mcp.consent.is_some();
    let discovery = provider.is_some_and(|provider| provider.client.resource_issuer().is_some());
    let oauth = settings.enabled
        && settings.oauth.is_some()
        && provider.is_some()
        && if settings.consent.is_some() {
            has_consent
        } else {
            discovery
        };
    let consent = oauth && has_consent;
    ResponseData::from_data(McpPolicyData {
        enabled: settings.enabled,
        endpoint_path: crate::MCP_PATH.into(),
        api_keys: settings.enabled,
        oauth,
        consent,
        allow_proposals: settings.enabled
            && settings.allow_proposals
            && state.proposals.settings().enabled,
        allow_writes: consent && settings.allow_writes,
        can_manage_grants: actor.is_session(),
    })
}

fn ensure_session(actor: &Actor) -> Result<(), ApiError> {
    if actor.is_session() {
        Ok(())
    } else {
        Err(ApiError::unauthorized("Sign in to manage MCP grants"))
    }
}
pub async fn list(
    db: &DbConnection,
    actor: &Actor,
) -> Result<ResponseData<Vec<McpGrantData>>, ApiError> {
    ensure_session(actor)?;
    let grants = fgbudget_queries::active_mcp_grants(db, &actor.user_id, Utc::now()).await?;
    let rows = grants
        .into_iter()
        .map(|r| McpGrantData {
            id: r.id,
            client_id: r.client_id,
            may_write: r.may_write,
            budget_writes: r.budget_writes,
            created_at: r.created_at.timestamp(),
            expires_at: r.expires_at.timestamp(),
        })
        .collect();
    Ok(ResponseData::from_data(rows))
}
pub async fn revoke(
    db: &DbConnection,
    actor: &Actor,
    id: &str,
) -> Result<ResponseData<()>, ApiError> {
    ensure_session(actor)?;
    if !fgbudget_queries::revoke_mcp_grant(db, &actor.user_id, id, Utc::now()).await? {
        return Err(ApiError::not_found("MCP grant not found"));
    }
    Ok(ResponseData::from_data(()))
}
