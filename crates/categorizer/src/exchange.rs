use fgbudget_trace_context::{Operation, Unit};
use serde_json::Value;

use crate::{CategorizerError, Settings, transport};

/// Sends a chat completions body the caller built whole (a conversation with tools) over
/// this crate's transport, its resend rule and its answer cap, and returns the answer's
/// bytes unread. The caller reads them and owns every rule about what they may say.
pub async fn exchange(
    http: &reqwest::Client,
    settings: &Settings,
    body: &Value,
) -> Result<Vec<u8>, CategorizerError> {
    settings.ensure_valid()?;
    let asked = Unit::new(Operation::ModelChat).with_model(&settings.model);
    asked
        .run_result(transport::post(http, settings, body))
        .await
}

/// Opens a streaming completion: `request_timeout` bounds the wait for it to begin, and the
/// caller bounds the wait between its chunks. A partial answer cannot be replayed safely.
pub async fn stream_exchange(
    http: &reqwest::Client,
    settings: &Settings,
    body: &Value,
) -> Result<reqwest::Response, CategorizerError> {
    settings.ensure_valid()?;
    let bytes = serde_json::to_vec(body)
        .map_err(|_| CategorizerError::Transport("the request could not be encoded".into()))?;
    let asked = Unit::new(Operation::ModelChat).with_model(&settings.model);
    asked
        .run_result(transport::open_response(http, settings, bytes, true))
        .await
}
