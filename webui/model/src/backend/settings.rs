use async_trait::async_trait;

use super::Outcome;
use crate::{
    About, ApiKey, ApiKeyCreated, ApiKeyInput, Categorizer, Locale, McpGrant, McpPolicy, Member,
    ServerStatus,
};

#[async_trait(?Send)]
pub trait SettingsApi {
    async fn server_config(&self) -> Outcome<crate::ServerConfigData>;
    async fn update_server_config(
        &self,
        input: crate::ServerConfigInput,
    ) -> Outcome<crate::ServerConfigData>;
    async fn proposal_settings(&self) -> Outcome<crate::ProposalSettings>;
    async fn recurring_settings(&self) -> Outcome<crate::RecurringSettings>;
    async fn mcp_policy(&self) -> Outcome<McpPolicy>;
    async fn mcp_grants(&self) -> Outcome<Vec<McpGrant>>;
    async fn revoke_mcp_grant(&self, id: &str) -> Outcome;
    async fn members(&self) -> Outcome<Vec<Member>>;
    async fn api_keys(&self) -> Outcome<Vec<ApiKey>>;
    async fn create_api_key(&self, input: ApiKeyInput) -> Outcome<ApiKeyCreated>;
    async fn revoke_api_key(&self, id: i64) -> Outcome;
    /// How categories are suggested. About the server, not a budget.
    async fn categorizer(&self) -> Outcome<Categorizer>;
    async fn about(&self) -> Outcome<About>;
    /// Browser monitoring for the signed-in page; `rum` is `None` while it is off.
    async fn rum_config(&self) -> Outcome<crate::RumConfig>;
    /// How money and dates read in the open budget: its own preferences over the server's.
    async fn locale(&self) -> Outcome<Locale>;
    async fn status(&self) -> Outcome<ServerStatus>;
}
