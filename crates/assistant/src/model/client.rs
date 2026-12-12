use async_trait::async_trait;
use fgbudget_categorizer::{Settings, exchange};

use super::{ChatRequest, Model, ModelError, body, read};
use crate::Reply;

/// What a request may spend: the reply's own room, and the reasoning allowance on top while
/// `thinking` is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSettings {
    pub max_tokens: u32,
    pub thinking: bool,
    pub reasoning_tokens: u32,
}

/// An OpenAI-compatible chat completions endpoint with tool calling, reached through the
/// categorizer's transport: its client, trust roots, resends and answer cap.
pub struct ChatModel {
    http: reqwest::Client,
    endpoint: Settings,
    settings: ModelSettings,
}

impl ChatModel {
    pub fn new(http: reqwest::Client, endpoint: Settings, settings: ModelSettings) -> Self {
        Self {
            http,
            endpoint,
            settings,
        }
    }

    pub fn name(&self) -> &str {
        &self.endpoint.model
    }
}

#[async_trait]
impl Model for ChatModel {
    async fn chat(&self, request: ChatRequest<'_>) -> Result<Reply, ModelError> {
        let body = self.payload(request);
        let bytes = exchange(&self.http, &self.endpoint, &body).await?;
        read(&bytes)
    }

    async fn stream(
        &self,
        request: ChatRequest<'_>,
        journal: &dyn crate::Journal,
    ) -> Result<Reply, ModelError> {
        let mut body = self.payload(request);
        body["stream"] = true.into();
        let response =
            fgbudget_categorizer::stream_exchange(&self.http, &self.endpoint, &body).await?;
        super::stream::completion(response, journal, self.endpoint.request_timeout).await
    }
}

impl ChatModel {
    fn payload(&self, request: ChatRequest<'_>) -> serde_json::Value {
        let settings = self.settings;
        let mut max_tokens = settings.max_tokens;
        if settings.thinking {
            max_tokens = max_tokens.saturating_add(settings.reasoning_tokens);
        }
        body(&self.endpoint.model, request, max_tokens, settings.thinking)
    }
}
