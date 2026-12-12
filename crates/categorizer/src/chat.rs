use serde_json::Value;

use crate::ask::ask;
use crate::request::Question;
use crate::{CategorizerError, Settings};

/// One question for the same endpoint that is not a category choice: the caller's own fixed
/// instructions, its data and the JSON schema the answer must follow.
#[derive(Debug, Clone)]
pub struct ChatRequest<'a> {
    /// Fixed instruction text. Nothing untrusted belongs here.
    pub system: &'a str,
    pub user: String,
    /// For the answer itself; the reasoning allowance is added when thinking is on.
    pub max_tokens: u32,
    pub schema_name: &'a str,
    pub schema: Value,
}

/// Asks with the transport's retry rule and the truncation rule of `ask`, and returns the
/// first choice's text. The text is the model's: the caller validates it against its schema.
pub async fn complete(
    http: &reqwest::Client,
    settings: &Settings,
    chat: ChatRequest<'_>,
) -> Result<String, CategorizerError> {
    settings.ensure_valid()?;
    let question = Question {
        system: chat.system,
        user: &chat.user,
        answer_tokens: chat.max_tokens,
        schema_name: chat.schema_name,
        items: 1,
        schema: chat.schema,
    };
    Ok(ask(http, settings, &question).await?.text)
}
