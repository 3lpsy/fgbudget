use async_trait::async_trait;
use fgbudget_webui_model::{
    About, ApiKey, ApiKeyCreated, ApiKeyInput, Categorizer, Locale, McpGrant, McpPolicy, Member,
    PageApi, PageRequest, ServerStatus, SettingsApi,
};

use crate::client::{HttpBackend, Outcome};
use crate::{Method, Transport};

use crate::query::segment;

#[async_trait(?Send)]
impl<T: Transport> SettingsApi for HttpBackend<T> {
    async fn server_config(&self) -> Outcome<fgbudget_webui_model::ServerConfigData> {
        self.get(self.plain("/server-config")).await
    }
    async fn update_server_config(
        &self,
        input: fgbudget_webui_model::ServerConfigInput,
    ) -> Outcome<fgbudget_webui_model::ServerConfigData> {
        self.send_naming_field(Method::Patch, self.plain("/server-config"), &input)
            .await
    }

    async fn recurring_settings(&self) -> Outcome<fgbudget_webui_model::RecurringSettings> {
        self.get(self.plain("/recurring-settings")).await
    }
    async fn proposal_settings(&self) -> Outcome<fgbudget_webui_model::ProposalSettings> {
        self.get(self.plain("/proposal-settings")).await
    }
    async fn members(&self) -> Outcome<Vec<Member>> {
        self.get(self.scoped("/members")).await
    }

    async fn api_keys(&self) -> Outcome<Vec<ApiKey>> {
        let mut keys = Vec::new();
        let mut page = PageRequest::default();
        loop {
            let found = self.active_api_keys_page(page.clone()).await?;
            let next = page.following(&found);
            keys.extend(found.items);
            let Some(following) = next else {
                return Ok(keys);
            };
            page = following;
        }
    }

    async fn mcp_policy(&self) -> Outcome<McpPolicy> {
        self.get(self.plain("/mcp/policy")).await
    }

    async fn mcp_grants(&self) -> Outcome<Vec<McpGrant>> {
        self.get(self.plain("/mcp/grants")).await
    }

    async fn revoke_mcp_grant(&self, id: &str) -> Outcome {
        self.bare(
            Method::Delete,
            self.plain(&format!("/mcp/grants/{}", segment(id))),
        )
        .await
    }

    async fn create_api_key(&self, input: ApiKeyInput) -> Outcome<ApiKeyCreated> {
        self.send(Method::Post, self.plain("/api-keys"), &input)
            .await
    }

    async fn revoke_api_key(&self, id: i64) -> Outcome {
        self.bare(Method::Delete, self.plain(&format!("/api-keys/{id}")))
            .await
    }

    async fn categorizer(&self) -> Outcome<Categorizer> {
        self.get(self.plain("/categorizer")).await
    }

    async fn about(&self) -> Outcome<About> {
        self.get(self.plain("/about")).await
    }

    async fn rum_config(&self) -> Outcome<fgbudget_webui_model::RumConfig> {
        self.get(self.plain("/rum-config")).await
    }

    async fn locale(&self) -> Outcome<Locale> {
        self.get(self.scoped("/locale")).await
    }

    async fn status(&self) -> Outcome<ServerStatus> {
        self.get(self.plain("/status")).await
    }
}
