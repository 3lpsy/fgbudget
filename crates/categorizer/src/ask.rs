use fgbudget_trace_context::{Operation, Unit};

use crate::envelope::{self, Answer};
use crate::request::{self, Question};
use crate::{CategorizerError, Settings, transport};

// How often a question whose reply was cut at the token limit is asked again.
const TRUNCATED_RETRIES: u32 = 2;
// Doubling never takes a budget past this; a first budget above it is kept as it is.
const MAX_ESCALATED_TOKENS: u32 = 8192;

/// Asks one question. A reply cut at the token limit is asked for again with thinking off
/// and twice the tokens, never with the same request, which would be cut the same way.
pub(crate) async fn ask(
    http: &reqwest::Client,
    settings: &Settings,
    question: &Question<'_>,
) -> Result<Answer, CategorizerError> {
    let mut is_thinking = settings.thinking;
    let mut max_tokens = settings.token_budget(question.answer_tokens);
    let mut retries = 0;
    loop {
        let body = request::body(settings, question, max_tokens, is_thinking);
        let asked = Unit::new(Operation::ModelChat)
            .with_model(&settings.model)
            .with_items(question.items);
        let bytes = asked
            .run_result(transport::post(http, settings, &body))
            .await?;
        let more = max_tokens
            .saturating_mul(2)
            .min(MAX_ESCALATED_TOKENS.max(max_tokens));
        match envelope::read(&bytes, max_tokens) {
            Err(CategorizerError::TruncatedReply { .. })
                if retries < TRUNCATED_RETRIES && (is_thinking || more > max_tokens) =>
            {
                retries += 1;
                is_thinking = false;
                max_tokens = more;
            }
            answer => return answer,
        }
    }
}
