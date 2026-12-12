use async_trait::async_trait;

use super::Outcome;
use crate::{AssistantInfo, Conversation, ConversationDetail, Page, PageRequest, Turn};

/// The assistant: a chat that reads the budget and files proposals, never changes.
#[async_trait(?Send)]
pub trait AssistantApi {
    /// Whether it is on and what this sign-in may do with it. About the server.
    async fn assistant(&self) -> Outcome<AssistantInfo>;
    /// The person's own conversations in this budget, last changed first.
    async fn conversations_page(&self, page: PageRequest) -> Outcome<Page<Conversation>>;
    async fn conversation(&self, id: &str) -> Outcome<ConversationDetail>;
    /// A new conversation and its first turn. Takes as long as the model does.
    async fn start_conversation(&self, text: &str) -> Outcome<Turn>;
    async fn take_turn(&self, id: &str, text: &str) -> Outcome<Turn>;
    async fn stream_turn(
        &self,
        id: Option<&str>,
        text: &str,
        update: std::rc::Rc<dyn Fn(crate::TurnUpdate)>,
    ) -> Outcome<Turn> {
        let turn = match id {
            Some(id) => self.take_turn(id, text).await?,
            None => self.start_conversation(text).await?,
        };
        update(crate::TurnUpdate::Started(turn.conversation.id.clone()));
        for message in &turn.messages {
            if message.step.is_some() {
                update(crate::TurnUpdate::Step(message.clone()));
            } else if message.role == crate::AssistantRole::Assistant
                && let Some(text) = &message.text
            {
                update(crate::TurnUpdate::Text(text.clone()));
            }
        }
        Ok(turn)
    }
    async fn delete_conversation(&self, id: &str) -> Outcome;
}
