use std::sync::Arc;
use std::time::Duration;

use axum::http::HeaderValue;
use axum::http::header::RETRY_AFTER;
use axum::response::{IntoResponse, Response};
use fgbudget_actual_queries::Payee;
use fgbudget_inbox::{AskError, Inbox, Proposal, Unanswered};
use fgbudget_wire::{Confidence, SuggestedData, SuggestionError};
use fgbudget_wire_meta::ApiError;
use fgbudget_worker_api::WorkerControl;

use fgbudget_handlers::errors::inbox_error;

/// How soon a request that found its budget busy is worth sending again.
const BUSY_RETRY_SECS: u32 = 2;

/// Why no suggestion was asked for: the API's error, and for a 429 when to ask again,
/// which the answer carries as `Retry-After`.
#[derive(Debug)]
pub struct SuggestRefusal {
    error: ApiError,
    retry_after_secs: Option<u32>,
}

impl From<SuggestRefusal> for ApiError {
    fn from(refusal: SuggestRefusal) -> Self {
        refusal.error
    }
}

impl From<ApiError> for SuggestRefusal {
    fn from(error: ApiError) -> Self {
        Self {
            error,
            retry_after_secs: None,
        }
    }
}

impl IntoResponse for SuggestRefusal {
    fn into_response(self) -> Response {
        let mut response = self.error.into_response();
        if let Some(secs) = self.retry_after_secs {
            let headers = response.headers_mut();
            headers.insert(RETRY_AFTER, HeaderValue::from(secs));
        }
        response
    }
}

fn disabled() -> ApiError {
    ApiError::feature_disabled("No model suggests categories on this server")
}

/// The inbox of a server whose model answers questions, or the refusal without one.
pub(super) fn asked(bridge: Option<&Arc<dyn WorkerControl>>) -> Result<&Arc<Inbox>, ApiError> {
    let inbox = bridge.map(|worker| worker.inbox());
    inbox
        .filter(|inbox| inbox.is_model_backed())
        .ok_or_else(disabled)
}

// Whole seconds, rounded up, so a client that waits them is never early.
fn wait_secs(wait: Duration) -> u32 {
    let secs = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    u32::try_from(secs).unwrap_or(u32::MAX)
}

pub(crate) fn ask_error(error: AskError) -> SuggestRefusal {
    match error {
        AskError::Disabled => disabled().into(),
        AskError::Busy => SuggestRefusal {
            error: ApiError::busy(
                "Another suggestion for this budget is still being asked for. \
                 Try again in a moment",
            ),
            retry_after_secs: Some(BUSY_RETRY_SECS),
        },
        AskError::RateLimited(wait) => {
            let secs = wait_secs(wait);
            SuggestRefusal {
                error: ApiError::rate_limited(format!(
                    "Too many suggestions were asked for this minute. Try again in {secs} seconds"
                )),
                retry_after_secs: Some(secs),
            }
        }
        AskError::Inbox(error) => inbox_error(error).into(),
    }
}

/// Why the one transaction of a request got no answer, as that request's own error.
pub(super) fn unanswered(why: Unanswered) -> ApiError {
    match why {
        Unanswered::NotFound => ApiError::not_found("Transaction not found"),
        Unanswered::NotApplicable(why) => ApiError::invalid(why),
        Unanswered::Unavailable { is_timeout: true } => {
            ApiError::model_unavailable("The model did not answer in time")
        }
        Unanswered::Unavailable { is_timeout: false } => {
            ApiError::model_unavailable("The model could not be reached")
        }
        Unanswered::Unusable => ApiError::model_unusable("The model's reply could not be used"),
    }
}

/// The same for one row of many, where the others are still answered.
pub(super) fn row_error(why: Unanswered) -> SuggestionError {
    match why {
        Unanswered::NotFound => SuggestionError::NotFound,
        Unanswered::NotApplicable(_) => SuggestionError::NotApplicable,
        Unanswered::Unavailable { .. } => SuggestionError::ModelUnavailable,
        Unanswered::Unusable => SuggestionError::ModelUnusable,
    }
}

/// A proposal as the API answers it. `payee` is the budget's payee of a typed name; the
/// model is never asked for a payee or for notes.
pub(super) fn suggested(proposal: Proposal, payee: Option<&Payee>) -> SuggestedData {
    SuggestedData {
        category_id: proposal.category_id,
        category_name: proposal.category_name,
        confidence: if proposal.is_sure {
            Confidence::High
        } else {
            Confidence::Low
        },
        reason: proposal.reason,
        payee_id: payee.map(|payee| payee.id.clone()),
        payee_name: payee.map(|payee| payee.name.clone()),
        notes: None,
    }
}

/// The answer to a request that asked about one transaction.
pub(super) fn only(answers: Vec<Result<Proposal, Unanswered>>) -> Result<Proposal, SuggestRefusal> {
    let answer = answers.into_iter().next();
    let answer = answer.ok_or_else(|| ApiError::panic("Internal server error"))?;
    answer.map_err(|why| unanswered(why).into())
}
