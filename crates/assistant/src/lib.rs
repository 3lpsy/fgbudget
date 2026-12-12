//! The assistant's turn: a model with tool calling, asked on the server, that reads a budget
//! through the tools it is given and can do no more than they allow. No database, no HTTP
//! route: `fgbudget-assistant-routes` binds it to the tool layer and the stored conversations.

mod answer;
mod chat;
mod context;
mod model;
mod prompt;
mod service;
mod step;
mod tool;
mod turn;

#[cfg(test)]
mod tests;

pub use chat::{ChatMessage, Finish, Reply, ToolCall, ToolChoice};
pub use context::Prior;
pub use model::{ChatModel, ChatRequest, Model, ModelError, ModelSettings};
pub use prompt::{PromptFacts, system_prompt};
pub use service::{Admitted, Assistant, AssistantSettings, Busy};
pub use step::{Journal, Outcome, Step, StepOutcome};
pub use tool::{ToolAnswer, ToolClass, ToolSpec, Toolbox};
pub use turn::{Limits, TurnEnd, TurnInput, run_turn};
