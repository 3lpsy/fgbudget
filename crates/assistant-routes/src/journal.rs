use async_trait::async_trait;
use chrono::Utc;
use fgbudget_assistant::{Journal, Step};
use fgbudget_conversations::{Conversations, NewMessage, Role};

/// Stores each step of one turn as it ends, so a turn cut short keeps what it did.
pub(crate) struct Kept {
    pub events: Option<crate::stream::Events>,
    pub text: std::sync::Mutex<String>,
    pub store: Conversations,
    pub conversation_id: String,
    pub turn: u32,
}

impl Kept {
    pub fn interrupted_text(&self) -> Option<String> {
        let text = self
            .text
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (!text.is_empty()).then(|| text.clone())
    }
}

#[async_trait]
impl Journal for Kept {
    fn is_streaming(&self) -> bool {
        self.events.is_some()
    }
    fn is_stopped(&self) -> bool {
        self.events.as_ref().is_some_and(|tx| tx.is_closed())
    }
    async fn stopped(&self) {
        match &self.events {
            Some(tx) => tx.closed().await,
            None => std::future::pending().await,
        }
    }
    async fn delta(&self, text: &str) {
        if let Some(tx) = &self.events {
            self.text
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_str(text);
            let _ = tx
                .send(Ok(serde_json::json!({"event":"text","text":text})))
                .await;
        }
    }
    async fn step(&self, step: &Step) {
        let message = NewMessage {
            role: Role::Tool,
            text: None,
            tool: Some(step.tool.clone()),
            arguments: Some(step.arguments.to_string()),
            outcome: Some(step.outcome.as_str().to_owned()),
            summary: Some(step.summary.clone()),
            proposal_id: step.proposal_id.clone(),
        };
        let stored = self
            .store
            .append(&self.conversation_id, self.turn, message, Utc::now())
            .await;
        match stored {
            Ok(message) => {
                if let Some(tx) = &self.events {
                    self.text
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clear();
                    let _=tx.send(Ok(serde_json::json!({"event":"step","message":crate::data::message_data(&message)}))).await;
                }
            }
            Err(error) => {
                tracing::error!(%error,conversation_id=%self.conversation_id,"an assistant step could not be stored")
            }
        }
    }
}
