use async_trait::async_trait;

use super::ModelError;
use crate::{ChatMessage, Reply, ToolChoice, ToolSpec};

/// One request of a turn: the conversation so far and the tools on offer.
#[derive(Debug, Clone, Copy)]
pub struct ChatRequest<'a> {
    pub messages: &'a [ChatMessage],
    pub tools: &'a [ToolSpec],
    pub choice: ToolChoice,
}

/// The model a turn asks. `ChatModel` is the real one; tests script their own.
#[async_trait]
pub trait Model: Send + Sync {
    async fn chat(&self, request: ChatRequest<'_>) -> Result<Reply, ModelError>;

    async fn stream(
        &self,
        request: ChatRequest<'_>,
        journal: &dyn crate::Journal,
    ) -> Result<Reply, ModelError> {
        let reply = self.chat(request).await?;
        if let Some(text) = &reply.text {
            journal.delta(text).await;
        }
        Ok(reply)
    }
}
